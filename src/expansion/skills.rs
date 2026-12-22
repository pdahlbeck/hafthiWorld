//! Household specialties are fictional, not exclusive jobs or fixed social ranks.
use serde::{Deserialize, Serialize};

macro_rules! specialties {
    ($($skill:ident => $label:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Skill { $($skill),+ }
        impl Skill {
            const ALL: &[Self] = &[$(Self::$skill),+];
            pub fn label(self) -> &'static str {
                match self { $(Self::$skill => $label),+ }
            }
        }
    };
}

specialties! {
    CropGrowing => "Grain growing",
    Herding => "Herding",
    Dairying => "Dairying",
    Fowling => "Fowling",
    Hunting => "Hunting",
    Fishing => "Fishing",
    FishPreserving => "Fish preserving",
    Baking => "Baking",
    Brewing => "Brewing",
    Gardening => "Kitchen gardening",
    TimberFraming => "Timber framing",
    Woodcutting => "Woodcutting",
    Woodcarving => "Woodcarving",
    Boatbuilding => "Boatbuilding",
    Sailing => "Seafaring",
    Ropemaking => "Ropemaking",
    Blacksmithing => "Iron smithing",
    BronzeCasting => "Bronze casting",
    Silversmithing => "Silverworking",
    CharcoalBurning => "Charcoal burning",
    HideWorking => "Hide dressing",
    LeatherWorking => "Leatherworking",
    WoolSpinning => "Wool spinning",
    Weaving => "Weaving",
    Dyeing => "Textile dyeing",
    Pottery => "Pottery",
    Combs => "Comb making",
    Beads => "Bead making",
    Trade => "Trading",
    GuardDuty => "Guard duty",
}

pub(super) fn roll(seed: u64, slot: usize) -> [Skill; 2] {
    // SplitMix64 avalanche. No frame time, camera or external RNG is needed
    // after a game's seed is set; an old save without one uses a stable seed.
    fn mix(seed: u64) -> u64 {
        let n = (seed ^ (seed >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        n ^ (n >> 31)
    }
    let stream = seed.wrapping_add((slot as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15));
    let len = Skill::ALL.len() as u64;
    let first = (mix(stream) % len) as usize;
    let other = (mix(stream ^ 0x3c79ac492ba7b653) % (len - 1)) as usize;
    let second = other + usize::from(other >= first);
    [Skill::ALL[first], Skill::ALL[second]]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seed_five_has_no_boatbuilder_in_any_of_the_sixteen_offers() {
        assert_eq!(roll(5, 0)[0], Skill::Brewing);
        assert!((0..16).all(|slot| !roll(5, slot).contains(&Skill::Boatbuilding)));
    }

    #[test]
    fn seeded_variation_reaches_all_thirty_specialties_without_duplicate_adults() {
        let mut seen = Vec::new();
        for seed in 0..1024 {
            let pair = roll(seed, 0);
            assert_ne!(pair[0], pair[1]);
            assert_eq!(pair, roll(seed, 0));
            for skill in pair {
                if !seen.contains(&skill) {
                    seen.push(skill);
                }
            }
        }
        assert_eq!(seen.len(), 30);
        assert_ne!(roll(1, 0), roll(1, 1));
    }
}
