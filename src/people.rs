//! Persistent person records, independent of work, cargo and camera entities.
use crate::calendar::Date;
use std::collections::BTreeMap;

pub type PersonId = u32;

// Shared facts about completed work, not an opinion, title or reputation score.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeedKind {
    FinishedSecondFarmstead,
    FinishedOwnFarmstead,
    DeliveredSalt,
    PreservedFishBatch,
    SowedOwnField,
    ReapedOwnField,
    BroughtHomeSupplies,
    BuiltTradeShelf,
    LoadedWoolBundle,
    BuiltBoat,
    BuiltBrewHouse,
    BrewedAle,
    BroughtAleHome,
    BroughtFreshFish,
    BroughtGameHome,
    GatheredTimber,
    BuiltSmithy,
    DeliveredTools,
    StoredWeaponEquipment,
    CollectedTools,
    CollectedEquipment,
    AcquiredHens,
    AcquiredSheep,
    StoredOwnWool,
    BroughtWaterHome,
    AcquiredCow,
    AcquiredPig,
    AcquiredGoat,
    AcquiredGeese,
    BroughtGoatMilk,
    DeliveredFoodGift,
    DeliveredAlvaFoodGift,
    VisitedLind,
    VisitedAlva,
    BroughtLindTax,
    BroughtAlvaTax,
    ReturnedFromLindRaid,
    BroughtOwnMilk,
    PreparedWool,
    SpunWool,
    WoveCloth,
}
impl DeedKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::FinishedSecondFarmstead => "Finished farmstead 2",
            Self::FinishedOwnFarmstead => "Finished building the family farmstead",
            Self::DeliveredSalt => "Delivered traded salt",
            Self::BroughtHomeSupplies => "Brought supplies to their farmstead",
            Self::ReapedOwnField => "Reaped the family field",
            Self::SowedOwnField => "Sowed the family field",
            Self::PreservedFishBatch => "Preserved a batch of fish",
            Self::BuiltTradeShelf => "Built the shared shelf at the trade booth",
            Self::LoadedWoolBundle => "Loaded a wool bundle",
            Self::BuiltBoat => "Built a boat",
            Self::BuiltBrewHouse => "Built a brew house",
            Self::BrewedAle => "Brewed a batch of ale",
            Self::BroughtAleHome => "Brought a finished ale keg home",
            Self::BroughtFreshFish => "Brought fresh fish home",
            Self::BroughtGameHome => "Brought game home",
            Self::GatheredTimber => "Delivered two logs from the woodland",
            Self::BuiltSmithy => "Built the shared smithy",
            Self::DeliveredTools => "Delivered a tool batch to the shared store",
            Self::StoredWeaponEquipment => "Stored a batch of weapon equipment",
            Self::CollectedTools => "Collected a personal toolkit",
            Self::CollectedEquipment => "Collected personal game equipment",
            Self::AcquiredHens => "Brought two hens to the family farmstead",
            Self::AcquiredSheep => "Brought two sheep to the family farmstead",
            Self::StoredOwnWool => "Sheared and stored the family flock’s wool",
            Self::BroughtWaterHome => "Brought the first well water home",
            Self::AcquiredCow => "Brought a cow to the family pasture",
            Self::AcquiredPig => "Brought a pig to the family yard",
            Self::AcquiredGoat => "Brought a goat to the family yard",
            Self::AcquiredGeese => "Brought two geese to the family yard",
            Self::BroughtGoatMilk => "Brought the first goat milk home",
            Self::DeliveredFoodGift => "Delivered a food gift to Lind farm",
            Self::DeliveredAlvaFoodGift => "Delivered a food gift to Alva farm",
            Self::VisitedLind => "Returned from a visit to Lind farm",
            Self::VisitedAlva => "Returned from a visit to Alva farm",
            Self::ReturnedFromLindRaid => "Returned after the destruction of Lind farm",
            Self::BroughtLindTax => "Brought agreed tax grain home from Lind",
            Self::BroughtAlvaTax => "Brought agreed tax grain home from Alva",
            Self::SpunWool => "Spun a skein of wool yarn",
            Self::WoveCloth => "Wove a small piece of wool cloth",
            Self::PreparedWool => "Prepared the family’s wool fibres",
            Self::BroughtOwnMilk => "Brought the first milk from the family cow home",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Deed {
    pub date: Date,
    pub kind: DeedKind,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Person {
    pub name: String,
    // Year 1 is the first gameplay year. Founding adults were born before it.
    pub birth_year: i64,
    pub sibling: Option<PersonId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<PersonId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deeds: Vec<Deed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spouse: Option<PersonId>,
}
impl Person {
    pub fn age(&self, year: u64) -> u64 {
        // Use a signed wide intermediate: valid starting birth years may precede year 1.
        (i128::from(year) - i128::from(self.birth_year)).clamp(0, i128::from(u64::MAX)) as u64
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct People(BTreeMap<PersonId, Person>);

impl People {
    pub fn founder() -> Self {
        let mut people = Self::default();
        people.register(1);
        people
    }

    pub fn register(&mut self, id: PersonId) {
        // Name forms are from Pilgårds (G 280). These people, birth years
        // and their kinship are fictional; no record exists before arrival.
        let (name, birth_year) = match id {
            1 => ("Hegbjarn", -34),
            2 => ("Austain", -25),
            3 => ("Rodvisl", -30),
            _ => return,
        };
        self.0.entry(id).or_insert_with(|| Person {
            name: name.into(),
            birth_year,
            sibling: None,
            parent: None,
            deeds: Vec::new(),
            spouse: None,
        });
        if self.0.contains_key(&1) && self.0.contains_key(&3) {
            self.0.get_mut(&1).unwrap().sibling = Some(3);
            self.0.get_mut(&3).unwrap().sibling = Some(1);
        }
    }

    pub fn register_poultry_child(&mut self, year: u64) {
        // Name form from Tjängvide (G 110), not the historical person on the stone.
        self.0
            .entry(crate::poultry::CHILD)
            .or_insert_with(|| Person {
                name: "Hjorulf".into(),
                birth_year: i64::try_from(year).unwrap_or(i64::MAX).saturating_sub(8),
                sibling: None,
                parent: Some(1),
                deeds: Vec::new(),
                spouse: None,
            });
    }

    pub fn register_dairy_resident(&mut self, year: u64) {
        // Name inspired by the later Gotlandic inscription Ardre G 114.
        self.0
            .entry(crate::dairy::MILKER)
            .or_insert_with(|| Person {
                name: "Eilikn".into(),
                birth_year: i64::try_from(year).unwrap_or(i64::MAX).saturating_sub(33),
                sibling: None,
                parent: None,
                deeds: Vec::new(),
                spouse: None,
            });
    }

    pub fn register_hunter(&mut self, year: u64) {
        self.0
            .entry(crate::hunting::HUNTER)
            .or_insert_with(|| Person {
                name: "Sven".into(),
                birth_year: i64::try_from(year).unwrap_or(i64::MAX).saturating_sub(32),
                sibling: None,
                parent: None,
                spouse: None,
                deeds: Vec::new(),
            });
    }

    pub fn register_home_two(&mut self, year: u64) {
        use crate::settlers::HOME_TWO_MEMBERS;
        let [partner, elder, younger] = HOME_TWO_MEMBERS;
        if let Some(adult) = self.0.get_mut(&3) {
            adult.spouse = Some(partner);
        }
        let year = i64::try_from(year).unwrap_or(i64::MAX);
        for (id, name, age, parent, spouse) in [
            (partner, "Ragnhild", 29, None, Some(3)),
            (elder, "Orm", 9, Some(3), None),
            (younger, "Liv", 6, Some(3), None),
        ] {
            self.0.entry(id).or_insert_with(|| Person {
                name: name.into(),
                birth_year: year.saturating_sub(age),
                sibling: if id == elder {
                    Some(younger)
                } else if id == younger {
                    Some(elder)
                } else {
                    None
                },
                parent,
                spouse,
                deeds: Vec::new(),
            });
        }
    }

    pub(crate) fn register_home_two_birth(&mut self, birth_year: u64) {
        self.0
            .entry(crate::settlers::HOME_TWO_BORN)
            .or_insert_with(|| Person {
                name: "Fridbjorn".into(),
                birth_year: i64::try_from(birth_year).expect("validated birth year"),
                parent: Some(3),
                spouse: None,
                sibling: None,
                deeds: Vec::new(),
            });
    }

    pub fn register_expansion(&mut self, slot: usize, alternate: bool, year: u64) {
        let ([head, partner, child], names) = crate::expansion::candidate(slot, alternate);
        let year = i64::try_from(year).unwrap_or(i64::MAX);
        for (i, (id, age, parent, spouse)) in [
            (head, 31, None, Some(partner)),
            (partner, 29, None, Some(head)),
            (child, 8, Some(head), None),
        ]
        .into_iter()
        .enumerate()
        {
            self.0.entry(id).or_insert_with(|| Person {
                name: names[i].into(),
                birth_year: year.saturating_sub(age),
                parent,
                spouse,
                sibling: None,
                deeds: Vec::new(),
            });
        }
    }

    pub(crate) fn remove_visitors(&mut self, ids: [PersonId; 3]) {
        for id in ids {
            self.0.remove(&id);
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (PersonId, &Person)> {
        self.0.iter().map(|(&id, person)| (id, person))
    }

    pub fn get(&self, id: PersonId) -> Option<&Person> {
        self.0.get(&id)
    }

    /// Authored parent pairs were already displayed for these families. Keep
    /// that relationship independent of the adults' current partners, and
    /// never fill in a parent for a child whose other parent is unknown.
    pub fn parents_of(&self, id: PersonId) -> impl Iterator<Item = (PersonId, &Person)> {
        let primary = self.get(id).and_then(|person| person.parent);
        let other = match (id, primary) {
            (
                crate::settlers::HOME_TWO_ELDER
                | crate::settlers::HOME_TWO_YOUNGER
                | crate::settlers::HOME_TWO_BORN,
                Some(3),
            ) => Some(crate::settlers::HOME_TWO_PARTNER),
            (_, Some(parent)) => {
                crate::expansion::kin_group(id).and_then(|([head, partner, _], offset)| {
                    (offset == 2 && head == parent).then_some(partner)
                })
            }
            _ => None,
        };
        [primary, other]
            .into_iter()
            .flatten()
            .filter_map(|id| self.get(id).map(|person| (id, person)))
    }

    pub fn siblings_of(&self, id: PersonId) -> impl Iterator<Item = &Person> {
        let explicit = self.get(id).and_then(|person| person.sibling);
        self.0.iter().filter_map(move |(&other, person)| {
            (id != other
                && (explicit == Some(other)
                    || self.parents_of(id).any(|(parent, _)| {
                        self.parents_of(other)
                            .any(|(other_parent, _)| parent == other_parent)
                    })))
            .then_some(person)
        })
    }

    pub fn children_of(&self, id: PersonId) -> impl Iterator<Item = &Person> {
        self.0.iter().filter_map(move |(&child, person)| {
            self.parents_of(child)
                .any(|(parent, _)| parent == id)
                .then_some(person)
        })
    }

    pub fn record(&mut self, id: PersonId, date: Date, kind: DeedKind) {
        if let Some(person) = self.0.get_mut(&id) {
            person.deeds.push(Deed { date, kind });
        }
    }

    pub fn valid_history(&self, current: Date) -> bool {
        self.0.values().all(|person| {
            person
                .deeds
                .iter()
                .all(|deed| deed.date.valid_through(current))
                && person
                    .deeds
                    .windows(2)
                    .all(|pair| pair[0].date <= pair[1].date)
        })
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    // Until births/deaths arrive, there is exactly one record per arrived resident.
    pub fn valid_for(&self, year: u64, ids: impl Iterator<Item = PersonId>) -> bool {
        let mut ids: Vec<_> = ids.collect();
        ids.sort_unstable();
        self.0.keys().copied().eq(ids)
            && self.0.iter().all(|(&id, person)| {
                let name = person.name.trim();
                !name.is_empty()
                    && name.chars().count() <= 32
                    && !name.chars().any(char::is_control)
                    && i128::from(person.birth_year) <= i128::from(year)
                    && person.parent
                        == match id {
                            crate::poultry::CHILD => Some(1),
                            crate::settlers::HOME_TWO_ELDER
                            | crate::settlers::HOME_TWO_YOUNGER
                            | crate::settlers::HOME_TWO_BORN => Some(3),
                            _ => crate::expansion::kin_group(id)
                                .and_then(|([head, _, _], offset)| (offset == 2).then_some(head)),
                        }
                    && person.spouse.is_none_or(|other| {
                        other != id && self.get(other).is_some_and(|p| p.spouse == Some(id))
                    })
                    && person.parent.is_none_or(|parent| {
                        self.get(parent)
                            .is_some_and(|p| p.birth_year < person.birth_year)
                    })
                    && person.sibling.is_none_or(|other| {
                        other != id && self.get(other).is_some_and(|p| p.sibling == Some(id))
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{Calendar, YEAR_SECONDS};

    #[test]
    fn arrival_is_idempotent_and_records_only_real_residents_and_kin() {
        let mut roster = People::founder();
        assert_eq!(roster.get(1).unwrap().sibling, None);
        assert!(roster.get(2).is_none());
        assert!(roster.get(3).is_none());
        roster.register(3);
        assert!(roster.valid_for(1, [1, 3].into_iter()));
        assert!(roster.get(2).is_none());
        assert_eq!(roster.get(1).unwrap().sibling, Some(3));
        assert_eq!(roster.get(3).unwrap().sibling, Some(1));
        roster.register(2);
        let same = roster.clone();
        roster.register(2);
        roster.register(3);
        assert_eq!(roster, same);
        assert_eq!(roster.get(2).unwrap().sibling, None);
        assert!(!roster.valid_for(1, [1, 2, 2, 3].into_iter()));
        assert!(!roster.valid_for(1, [1, 2].into_iter()));
    }

    #[test]
    fn age_follows_calendar_year_and_not_arrival_or_wall_time() {
        let mut calendar = Calendar::default();
        let roster = People::founder();
        let founder = roster.get(1).unwrap();
        assert_eq!(founder.age(calendar.year), 35);
        calendar.advance(YEAR_SECONDS - 1.0);
        assert_eq!(founder.age(calendar.year), 35);
        calendar.advance(1.0);
        assert_eq!(founder.age(calendar.year), 36);
    }
}
