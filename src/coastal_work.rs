//! The coastal job's transport steps. Child of simulation, sharing its worker/cargo invariants.
use super::{
    HANDLING_SECONDS, HOME_DELIVERY, SPEED, STOCKPILE, SaltLocation, Settlement, Task, Worker,
};
use crate::fishing::{BATCH_SIZE, CoastalTask as C, FISHING_SPOT, FishLocation as F, SALTING_WORK};
use crate::fishing_boat as boat;
use bevy::prelude::Vec2;
impl Worker {
    fn coastal_start(&mut self, task: C) {
        self.start(Task::Coastal(task));
    }
    fn coastal_move(&mut self, seconds: &mut f32, goal: Vec2, next: C) {
        self.coastal_move_at(seconds, goal, next, SPEED);
    }
    fn coastal_move_at(&mut self, seconds: &mut f32, goal: Vec2, next: C, speed: f32) {
        let delta = goal - self.position;
        let travel = delta.length() / speed;
        if *seconds < travel {
            self.position += delta.normalize_or_zero() * speed * *seconds;
            *seconds = 0.0;
        } else {
            self.position = goal;
            *seconds -= travel;
            self.coastal_start(next);
        }
    }
    pub(super) fn advance_coastal(&mut self, seconds: &mut f32, s: &mut Settlement, task: C) {
        match task {
            C::ToExportPile => {
                return self.coastal_move(seconds, crate::trade::TRADE_WORK, C::LoadingExportWool);
            }
            C::ToBoat => {
                return self.coastal_move(
                    seconds,
                    crate::shipping::LANDING_WORK,
                    C::UnloadingExportWool,
                );
            }
            C::ReturnFromBoat => {
                self.coastal_move(seconds, crate::trade::TRADE_WORK, C::ReturnFromBoat);
                if self.position == crate::trade::TRADE_WORK {
                    self.start(Task::Idle);
                }
                return;
            }

            C::ToFishingSpot => return self.coastal_move(seconds, FISHING_SPOT, C::ToFishingPier),
            C::ToFishingPier => {
                return self.coastal_move(seconds, boat::PIER_START, C::BoardFishingBoat);
            }
            C::BoardFishingBoat => return self.coastal_move(seconds, boat::BERTH, C::RowOut),
            C::RowOut => {
                return self.coastal_move_at(
                    seconds,
                    boat::grounds(self),
                    C::FishingAfloat,
                    boat::ROW_SPEED,
                );
            }
            C::RowBack => {
                return self.coastal_move_at(seconds, boat::BERTH, C::LandCatch, boat::ROW_SPEED);
            }
            C::LandCatch => return self.coastal_move(seconds, boat::PIER_START, C::ReturningFresh),
            C::ReturningFresh => return self.coastal_move(seconds, STOCKPILE, C::StoringFresh),
            C::ToBrineStore => return self.coastal_move(seconds, STOCKPILE, C::LoadingBrineSalt),
            C::ToTableWithSalt => return self.coastal_move(seconds, SALTING_WORK, C::DepositSalt),
            C::BackForRaw => return self.coastal_move(seconds, STOCKPILE, C::LoadingRaw),
            C::ToTableWithRaw => return self.coastal_move(seconds, SALTING_WORK, C::DepositRaw),
            C::BackWithPreserved => {
                return self.coastal_move(seconds, STOCKPILE, C::StoringPreserved);
            }
            C::ToPickPreserved => {
                return self.coastal_move(seconds, SALTING_WORK, C::LoadingPreserved);
            }
            C::ToMealStore => return self.coastal_move(seconds, STOCKPILE, C::LoadingMeal),
            C::ToFishHome => return self.coastal_move(seconds, HOME_DELIVERY, C::UnloadingMeal),
            _ => {}
        }
        let duration = match task {
            C::Fishing | C::FishingAfloat => 8.0,
            C::Salting => 6.0,
            _ => HANDLING_SECONDS,
        };
        let used = (*seconds).min(duration - self.handling);
        *seconds -= used;
        self.handling += used;
        if self.handling < duration {
            return;
        }
        match task {
            C::LoadingExportWool => {
                assert_eq!(
                    s.flock.wool[self.target],
                    crate::livestock::WoolLocation::Trader
                );
                s.flock.wool[self.target] = crate::livestock::WoolLocation::Carried;
                self.carrying_wool = Some(self.target);
                self.coastal_start(C::ToBoat);
            }
            C::UnloadingExportWool => {
                let wool = self.carrying_wool.take().expect("outbound wool cargo");
                s.flock.wool[wool] = crate::livestock::WoolLocation::Aboard;
                s.people.record(
                    self.id,
                    s.calendar.date(),
                    crate::people::DeedKind::LoadedWoolBundle,
                );
                self.coastal_start(C::ReturnFromBoat);
            }
            C::FishingAfloat => {
                if self.fresh_fishing_trip() {
                    let fresh = s.fishery.fresh.as_mut().expect("fresh trip");
                    assert_eq!(fresh.location, F::Uncaught);
                    fresh.location = F::CarriedRaw;
                    fresh.caught += 1;
                } else {
                    assert!(s.fishery.catch_aboard(self.target));
                }
                self.carrying_fish = Some(self.target);
                self.coastal_start(C::RowBack);
            }
            C::Fishing => {
                assert!(s.fishery.catch(self.target));
                self.coastal_start(C::LoadingFresh);
            }
            C::LoadingFresh => {
                assert_eq!(s.fishery.fish[self.target], F::FreshAtShore);
                s.fishery.fish[self.target] = F::CarriedRaw;
                self.carrying_fish = Some(self.target);
                self.coastal_start(C::ReturningFresh);
            }
            C::StoringFresh => {
                if self.fresh_fishing_trip() {
                    self.coastal_start(C::ToFishHome);
                    return;
                }
                let fish = self.carrying_fish.take().expect("fresh catch cargo");
                s.fishery.fish[fish] = F::RawStored;
                self.start(Task::Idle);
            }
            C::LoadingBrineSalt => {
                assert_eq!(
                    s.fishery
                        .salting_salt_for(&s.barter.salt, s.expansion.named_batch_staged()),
                    Some(self.target)
                );
                s.barter.salt[self.target] = SaltLocation::Carried;
                self.carrying_salt = Some(self.target);
                self.coastal_start(C::ToTableWithSalt);
            }
            C::DepositSalt => {
                let salt = self.carrying_salt.take().expect("salting salt cargo");
                s.barter.salt[salt] = SaltLocation::AtSalting;
                self.target = s.fishery.first(F::RawStored).expect("reserved raw fish");
                self.coastal_start(C::BackForRaw);
            }
            C::LoadingRaw => {
                assert_eq!(s.fishery.fish[self.target], F::RawStored);
                s.fishery.fish[self.target] = F::CarriedRaw;
                self.carrying_fish = Some(self.target);
                self.coastal_start(C::ToTableWithRaw);
            }
            C::DepositRaw => {
                let fish = self.carrying_fish.take().expect("raw salting cargo");
                s.fishery.fish[fish] = F::RawAtTable;
                if s.fishery.count(F::RawAtTable) == BATCH_SIZE {
                    if s.expansion.named_batch_staged() {
                        crate::expansion::salting::claim_named(s);
                        self.start(Task::Idle);
                    } else if crate::expansion::salting::claim(s) {
                        self.start(Task::Idle);
                    } else {
                        self.coastal_start(C::Salting);
                    }
                } else {
                    self.target = s.fishery.first(F::RawStored).expect("second raw fish");
                    self.coastal_start(C::BackForRaw);
                }
            }
            C::Salting => {
                assert!(s.fishery.preserve(&mut s.barter.salt));
                self.target = s.fishery.first(F::PreservedAtTable).expect("salted output");
                self.coastal_start(C::LoadingPreserved);
            }
            C::LoadingPreserved => {
                assert_eq!(s.fishery.fish[self.target], F::PreservedAtTable);
                s.fishery.fish[self.target] = F::CarriedPreserved;
                self.carrying_fish = Some(self.target);
                self.coastal_start(C::BackWithPreserved);
            }
            C::StoringPreserved => {
                let fish = self.carrying_fish.take().expect("preserved fish cargo");
                s.fishery.fish[fish] = F::PreservedStored;
                if let Some(next) = s.fishery.first(F::PreservedAtTable) {
                    self.target = next;
                    self.coastal_start(C::ToPickPreserved);
                } else {
                    self.start(Task::Idle);
                }
            }
            C::LoadingMeal => {
                // Another household may claim this shared portion while we walk.
                if s.fishery.fish[self.target] != F::PreservedStored {
                    self.start(Task::Idle);
                    return;
                }
                s.fishery.fish[self.target] = F::CarriedPreserved;
                self.carrying_fish = Some(self.target);
                self.coastal_start(C::ToFishHome);
            }
            C::UnloadingMeal => {
                let fish = self.carrying_fish.take().expect("home fish cargo");
                if self.fresh_fishing_trip() {
                    let fresh = s.fishery.fresh.as_mut().expect("fresh delivery");
                    assert_eq!(fresh.location, F::CarriedRaw);
                    fresh.location = F::Home(self.home_id);
                    self.target = 0;
                } else {
                    s.fishery.fish[fish] = F::Home(self.home_id);
                }
                self.start(Task::FromHome);
            }
            _ => unreachable!("movement handled above"),
        }
    }
}
