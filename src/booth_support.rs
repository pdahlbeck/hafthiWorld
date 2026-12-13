//! An optional household contribution to the shared trading booth.
use super::{LogLocation, SPEED, STOCKPILE, Settlement, Task, Worker};
use crate::{people::DeedKind, trade::SaltLocation, woodland::Route};
use bevy::prelude::*;

pub const WORK: Vec2 = crate::trade::TRADE_WORK;
const WORK_SECONDS: f32 = 4.;
const FOOD_MARGIN: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    Fetch,
    Carry,
    Fit,
}
impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fetch => "Going to fetch timber for the trade booth",
            Self::Carry => "Carrying timber for the trade booth",
            Self::Fit => "Fitting a shared shelf at the trade booth",
        }
    }
}

impl Settlement {
    pub fn booth_supported(&self) -> bool {
        self.logs.contains(&LogLocation::BoothShelf)
    }

    fn booth_support_blocker(&self) -> Option<&'static str> {
        if self.booth_supported() {
            Some("The household has already built a shelf for the trade booth.")
        } else if !self.barter.salt.iter().any(|salt| {
            matches!(
                salt,
                SaltLocation::Stored | SaltLocation::AtSalting | SaltLocation::Consumed
            )
        }) {
            Some("Complete a shore exchange before supporting the booth.")
        } else if crate::homestead::food(self, 1) < FOOD_MARGIN {
            Some("Keep three portions in the founder's pantry before sending someone to the booth.")
        } else if self.stored() <= self.timber_build_need() + self.timber_winter_need() {
            Some("The booth needs one spare log after building and winter reserves.")
        } else {
            None
        }
    }

    pub fn order_booth_support(&mut self) -> &'static str {
        if self.booth_support_ordered {
            return "The founder is already committed to the trade booth.";
        }
        if let Some(reason) = self.booth_support_blocker() {
            return reason;
        }
        self.booth_support_ordered = true;
        "Shelf ordered. The founder finishes current work before taking one spare log to the booth."
    }

    pub(crate) fn valid_booth_support(&self, workers: &[Worker]) -> bool {
        let n = self.count(LogLocation::BoothShelf);
        n <= 1
            && !(n == 1 && self.booth_support_ordered)
            && workers.iter().all(|w| {
                let Task::BoothSupport(phase) = w.task else {
                    return true;
                };
                self.booth_support_ordered
                    && w.id == 1
                    && match phase {
                        Phase::Fetch => w.carrying.is_none(),
                        Phase::Carry | Phase::Fit => w
                            .carrying
                            .is_some_and(|i| self.logs.get(i) == Some(&LogLocation::Carried)),
                    }
                    && (phase != Phase::Fit
                        || (w.position == WORK && (0.0..WORK_SECONDS).contains(&w.handling)))
            })
    }
}

impl Worker {
    pub(super) fn choose_booth_support(&mut self, s: &Settlement) -> bool {
        if self.id != 1 || !s.booth_support_ordered || s.booth_support_blocker().is_some() {
            return false;
        }
        let Some(route) = Route::plan_avoiding(self.position, STOCKPILE, |p| {
            crate::expansion::blocks(p, &s.expansion)
        }) else {
            return false;
        };
        self.start(Task::BoothSupport(Phase::Fetch));
        self.woodland_route = Some(route);
        true
    }

    pub(super) fn advance_booth_support(
        &mut self,
        seconds: &mut f32,
        s: &mut Settlement,
        phase: Phase,
    ) {
        if phase != Phase::Fit {
            let route = self
                .woodland_route
                .as_mut()
                .expect("booth walker has a route");
            while let Some(goal) = route.next() {
                let delta = goal - self.position;
                let travel = delta.length() / SPEED;
                if *seconds < travel {
                    self.position += delta.normalize_or_zero() * SPEED * *seconds;
                    *seconds = 0.;
                    return;
                }
                self.position = goal;
                *seconds -= travel;
                route.arrive();
            }
            if phase == Phase::Carry {
                self.start(Task::BoothSupport(Phase::Fit));
            } else if s.booth_support_blocker().is_none()
                && let Some(i) = s.logs.iter().position(|&l| l == LogLocation::Stored)
                && let Some(route) = Route::plan_avoiding(STOCKPILE, WORK, |p| {
                    crate::expansion::blocks(p, &s.expansion)
                })
            {
                s.logs[i] = LogLocation::Carried;
                self.carrying = Some(i);
                self.start(Task::BoothSupport(Phase::Carry));
                self.woodland_route = Some(route);
            } else {
                // Conditions changed en route: do not take a log that became needed.
                self.start(Task::Idle);
            }
            return;
        }
        let used = (*seconds).min(WORK_SECONDS - self.handling);
        *seconds -= used;
        self.handling += used;
        if self.handling >= WORK_SECONDS {
            let i = self.carrying.take().expect("actual booth timber");
            s.logs[i] = LogLocation::BoothShelf;
            s.booth_support_ordered = false;
            s.people
                .record(self.id, s.calendar.date(), DeedKind::BuiltTradeShelf);
            self.start(Task::Idle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_shelf_needs_real_trade_surplus_and_an_actual_log() {
        let mut s = Settlement::default();
        for log in &mut s.logs[..2] {
            *log = LogLocation::Stored;
        }
        assert!(s.order_booth_support().contains("shore exchange"));
        s.barter.salt[0] = SaltLocation::Consumed;
        assert!(s.order_booth_support().contains("three portions"));
        s.establish_poultry();
        let p = s.poultry.as_mut().unwrap();
        p.eggs[..3].fill(crate::poultry::Egg::Pantry);
        p.delivered = 3;
        p.laid = 3;
        s.household.hearth.request();
        assert!(s.order_booth_support().contains("spare log"));
        s.household.hearth.ordered = false;
        assert!(s.order_booth_support().starts_with("Shelf ordered"));
        let mut w = Worker::default();
        for _ in 0..150 {
            w.advance(0.125, &mut s);
            assert!(s.valid_booth_support(std::slice::from_ref(&w)));
            if matches!(w.task, Task::BoothSupport(Phase::Carry)) {
                break;
            }
        }
        let n = w.carrying.unwrap();
        assert_eq!(s.logs[n], LogLocation::Carried);
        assert!(s.people.get(1).unwrap().deeds.is_empty());
        let serialized = serde_json::to_string(&(s, w)).unwrap();
        let (mut s, mut w): (Settlement, Worker) = serde_json::from_str(&serialized).unwrap();
        for _ in 0..200 {
            w.advance(0.125, &mut s);
            assert!(s.valid_booth_support(std::slice::from_ref(&w)));
            if s.booth_supported() {
                break;
            }
        }
        assert_eq!(s.logs[n], LogLocation::BoothShelf);
        assert_eq!(s.stored(), 1);
        assert_eq!(
            s.people
                .get(1)
                .unwrap()
                .deeds
                .iter()
                .filter(|d| d.kind == DeedKind::BuiltTradeShelf)
                .count(),
            1
        );
        assert!(s.order_booth_support().contains("already built"));
    }
}
