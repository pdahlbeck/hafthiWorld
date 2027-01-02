//! Resident inspection and contextual orders for the same shared settlement.
use crate::{
    camera::{CameraInput, CameraMode, CameraRig},
    farming::GrainLocation,
    fishing::{CoastalTask as C, FishLocation},
    livestock::WoolLocation,
    orders::{ORDER_PANEL_BOTTOM, ORDER_PANEL_HEIGHT, OrderButton, OrderInput, OrderState},
    remote_farm::Site,
    simulation::{HelperDuty, LogLocation, Settlement, Task, Worker},
    trade::SaltLocation,
};
use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress, Button},
    window::PrimaryWindow,
};
use std::fmt::Write;

const PANEL_WIDTH: f32 = 330.0;
const PANEL_TOP: f32 = 20.0;
const PANEL_HEIGHT: f32 = 356.0;
const HOUSEHOLD_PANEL_HEIGHT: f32 = 460.0;
const EXPANSION_PANEL_HEIGHT: f32 = 535.0;
const HOUSEHOLD_LINKS: usize = 7;
pub(crate) const RESIDENT_PANEL_HEIGHT: f32 = 302.0;
const RESIDENT_PANEL_BOTTOM: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Component)]
enum ResidentAction {
    Woodland,
    Sow,
    Reap,
    Shear,
    BringFood,
    BringFuel,
    Fish,
    SaltFish,
    CollectEgg,
    FeedHens,
    MilkCow,
    Hunt,
    HuntLocal,
    WoodlandLocal,
    PreserveFish,
    SowOwnField,
    ReapOwnField,
    GatherCraft,
    PrepareWool,
    SpinWool,
    WeaveCloth,
    BuildBoat,
    BuildBrewery,
    RepeatBrew,
    ServeAle,
    BuildSmithy,
    WorkSmithy,
    ForgeEquipment,
    RepeatSmithy,
    CollectTools,
    CollectEquipment,
    AcquireHens,
    AcquireSheep,
    ShearOwn,
    FishBuiltBoat,
    FetchWater,
    AcquireCow,
    AcquirePig,
    AcquireGoat,
    AcquireGeese,
    MilkOwnGoat,
    MilkOwnCow,
    DonateFood,
    DonateAlva,
    CancelGift,
}
impl ResidentAction {
    const ALL: [Self; 45] = [
        Self::Woodland,
        Self::Sow,
        Self::Reap,
        Self::Shear,
        Self::BringFood,
        Self::BringFuel,
        Self::Fish,
        Self::SaltFish,
        Self::CollectEgg,
        Self::FeedHens,
        Self::MilkCow,
        Self::Hunt,
        Self::HuntLocal,
        Self::WoodlandLocal,
        Self::PreserveFish,
        Self::SowOwnField,
        Self::ReapOwnField,
        Self::GatherCraft,
        Self::PrepareWool,
        Self::SpinWool,
        Self::WeaveCloth,
        Self::BuildBoat,
        Self::BuildBrewery,
        Self::RepeatBrew,
        Self::ServeAle,
        Self::BuildSmithy,
        Self::WorkSmithy,
        Self::ForgeEquipment,
        Self::RepeatSmithy,
        Self::CollectTools,
        Self::CollectEquipment,
        Self::AcquireHens,
        Self::AcquireSheep,
        Self::ShearOwn,
        Self::FishBuiltBoat,
        Self::FetchWater,
        Self::AcquireCow,
        Self::AcquirePig,
        Self::AcquireGoat,
        Self::AcquireGeese,
        Self::MilkOwnGoat,
        Self::MilkOwnCow,
        Self::DonateFood,
        Self::DonateAlva,
        Self::CancelGift,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Woodland => "Woodland",
            Self::Sow => "Sow",
            Self::Reap => "Harvest",
            Self::Shear => "Shear",
            Self::BringFood => "Bring food",
            Self::BringFuel => "Bring firewood",
            Self::Fish => "Fish / pause fresh trips",
            Self::SaltFish => "Send fish to salting",
            Self::CollectEgg => "Collect egg",
            Self::FeedHens => "Feed hens",
            Self::MilkCow => "Milk a cow",
            Self::Hunt => "Go hunting",
            Self::HuntLocal => "Go hunting / pause",
            Self::WoodlandLocal => "Cut timber / pause",
            Self::PreserveFish => "Preserve one batch",
            Self::SowOwnField => "Sow own field",
            Self::ReapOwnField => "Harvest own field",
            Self::GatherCraft => "Gather craft wool",
            Self::PrepareWool => "Prepare wool",
            Self::SpinWool => "Spin wool",
            Self::WeaveCloth => "Weave cloth",
            Self::BuildBoat => "Build boat",
            Self::BuildBrewery => "Build brew house & brew",
            Self::RepeatBrew => "Brew repeat / pause",
            Self::ServeAle => "Deliver ale / pause",
            Self::BuildSmithy => "Build shared smithy",
            Self::WorkSmithy => "Work shared smithy",
            Self::ForgeEquipment => "Forge weapons",
            Self::RepeatSmithy => "Smithy repeat / pause",
            Self::CollectTools => "Collect tools",
            Self::CollectEquipment => "Collect equipment",
            Self::AcquireHens => "Acquire hens",
            Self::AcquireSheep => "Acquire sheep",
            Self::ShearOwn => "Shear own sheep",
            Self::FishBuiltBoat => "Fish with built boat / pause",
            Self::FetchWater => "Fetch water",
            Self::AcquireCow => "Acquire cow",
            Self::AcquirePig => "Acquire pig",
            Self::AcquireGoat => "Acquire goat",
            Self::AcquireGeese => "Acquire geese",
            Self::MilkOwnGoat => "Milk own goat",
            Self::MilkOwnCow => "Milk own cow",
            Self::DonateFood => "Donate food to Lind",
            Self::DonateAlva => "Donate food to Alva",
            Self::CancelGift => "Cancel queued gift",
        }
    }

    fn allowed(self, id: u32, s: &Settlement, worker: Option<&Worker>) -> bool {
        if id == crate::poultry::CHILD {
            return s.poultry.is_some() && matches!(self, Self::CollectEgg | Self::FeedHens);
        }
        if id == crate::dairy::MILKER {
            return s.dairy.is_some() && matches!(self, Self::MilkCow | Self::FetchWater);
        }
        if id == crate::settlers::HOME_TWO_PARTNER {
            return s.homestead.arrived && s.homestead.family.is_some() && self == Self::FetchWater;
        }
        if id == crate::hunting::HUNTER {
            return s.hunt.is_some() && self == Self::Hunt;
        }
        if s.expansion.local_child(id).is_some() {
            return matches!(self, Self::CollectEgg | Self::FeedHens);
        }
        if self == Self::DonateFood {
            return s.expansion.can_order_gift(id, s);
        }
        if self == Self::DonateAlva {
            return s.expansion.can_order_gift_at(id, s, Site::Alva);
        }
        if self == Self::CancelGift {
            return s.expansion.can_cancel_gift(id);
        }
        if self == Self::AcquireGeese {
            return s.expansion.can_order_geese(id);
        }
        if self == Self::AcquireGoat {
            return s.expansion.can_order_goat(id);
        }
        if self == Self::MilkOwnGoat {
            return s.expansion.can_order_goat_milk(id);
        }
        if self == Self::AcquirePig {
            return s.expansion.can_order_pig(id);
        }
        if self == Self::AcquireCow {
            return s.expansion.can_order_cow(id);
        }
        if self == Self::MilkOwnCow {
            return s.expansion.can_order_milk(id);
        }
        if self == Self::FetchWater {
            return s.expansion.can_order_water(id);
        }
        if self == Self::AcquireSheep {
            return s.expansion.can_order_sheep(id);
        }
        if self == Self::ShearOwn {
            return s.expansion.can_shear_own(id);
        }
        if self == Self::AcquireHens {
            return s.expansion.can_order_hens(id);
        }
        if self == Self::BuildSmithy {
            return s.expansion.can_build_smithy(id)
                && (id > 3 || worker.is_some_and(|w| w.id == id));
        }
        if self == Self::ForgeEquipment {
            return s.expansion.can_order_equipment(id)
                && (id > 3 || worker.is_some_and(|w| w.id == id));
        }
        if self == Self::WorkSmithy {
            return s.expansion.can_work_smithy(id)
                && (id > 3 || worker.is_some_and(|w| w.id == id));
        }
        if self == Self::CollectEquipment {
            return s.expansion.can_collect_equipment(id)
                && (id > 3 || worker.is_some_and(|w| w.id == id));
        }
        if self == Self::CollectTools {
            return s.expansion.can_collect_tools(id)
                && (id > 3 || worker.is_some_and(|w| w.id == id));
        }
        if self == Self::ServeAle {
            return s.expansion.can_serve_ale(id);
        }
        if self == Self::RepeatBrew {
            return s.expansion.can_repeat_brew(id);
        }
        if self == Self::RepeatSmithy {
            return s.expansion.can_repeat_smithy(id)
                && (id > 3 || worker.is_some_and(|w| w.id == id));
        }
        if self == Self::WoodlandLocal {
            return s.expansion.can_order_forestry(id);
        }
        if self == Self::HuntLocal {
            return s.expansion.can_order_hunt(id);
        }
        if self == Self::FishBuiltBoat {
            return s.expansion.can_order_skiff(id);
        }
        if self == Self::BuildBoat || self == Self::BuildBrewery {
            return s.expansion.can_order_workshop(
                id,
                if self == Self::BuildBoat {
                    crate::expansion::workshops::Trade::Boat
                } else {
                    crate::expansion::workshops::Trade::Brewery
                },
            );
        }
        if self == Self::WeaveCloth {
            return s.expansion.can_weave_cloth(id);
        }
        if self == Self::SpinWool {
            return s.expansion.can_spin_wool(id);
        }
        if self == Self::PrepareWool {
            return s.expansion.can_prepare_wool(id, s.flock.craft_location());
        }
        if self == Self::GatherCraft {
            return s.expansion.can_order_craft(id)
                && !matches!(
                    s.flock.craft_location(),
                    Some(crate::livestock::CraftLocation::Home(_))
                );
        }
        if self == Self::PreserveFish {
            return s.expansion.can_order_preserving(id);
        }
        if matches!(self, Self::SowOwnField | Self::ReapOwnField) {
            return s.expansion.can_order_own_sowing(id);
        }
        if matches!(self, Self::BringFood | Self::BringFuel) && s.expansion.can_order_supplies(id) {
            return true;
        }
        let Some(w) = worker.filter(|w| w.id == id) else {
            return false;
        };
        match self {
            Self::Woodland | Self::Sow | Self::Reap | Self::Shear => matches!(id, 1 | 2),
            Self::BringFood | Self::BringFuel => {
                matches!(id, 1 | 2) || (id == 3 && s.homestead.arrived)
            }
            Self::Fish | Self::SaltFish => {
                w.role == crate::simulation::WorkerRole::Coastal
                    || (id == 1 && !s.coastal_assigned && !s.helper_requested)
            }
            _ => false,
        }
    }

    fn order(self, id: u32, s: &mut Settlement, worker: Option<&Worker>, ui: &mut OrderState) {
        if !self.allowed(id, s, worker) {
            return;
        }
        if !matches!(self, Self::MilkOwnCow | Self::MilkOwnGoat) {
            s.expansion.cancel_queued_milk(id);
        }
        if self != Self::WeaveCloth {
            s.expansion.cancel_queued_weaving(id);
        }
        if self != Self::SpinWool {
            s.expansion.cancel_queued_spinning(id);
        }
        if self != Self::PrepareWool {
            s.expansion.cancel_queued_preparation(id);
        }
        if self != Self::FetchWater {
            s.expansion.cancel_queued_water(id);
        }
        if self != Self::ForgeEquipment {
            s.expansion.cancel_queued_equipment(id);
        }
        if self != Self::CollectEquipment {
            s.expansion.cancel_queued_collection(id);
        }
        if self != Self::CollectTools {
            s.expansion.cancel_queued_tools(id);
        }
        if !matches!(self, Self::RepeatBrew | Self::ServeAle) {
            s.expansion.pause_brew_repeat(id);
            s.expansion.pause_ale_deliveries(id);
        }
        if !matches!(self, Self::RepeatSmithy | Self::WorkSmithy) {
            s.expansion.pause_smithy_repeat(id);
        }
        if self != Self::WoodlandLocal {
            s.expansion.pause_forestry(id);
        }
        if self != Self::HuntLocal {
            s.expansion.pause_hunt(id);
        }
        if self != Self::FishBuiltBoat {
            s.expansion.pause_skiff(id);
        }
        let duty = match self {
            Self::Woodland => Some(HelperDuty::Woodland),
            Self::Sow | Self::Reap => Some(HelperDuty::Field),
            Self::Shear => Some(HelperDuty::Sheep),
            Self::BringFood => Some(HelperDuty::Food),
            Self::BringFuel => Some(HelperDuty::Fuel),
            _ => None,
        };
        // Transfer only this shared job. The previous worker completes any
        // physical cargo, then the new worker can reserve the next item.
        if let Some(duty) = duty {
            if id == 2 && s.helper_duty != duty {
                s.assign_helper(duty);
                if duty == HelperDuty::Woodland
                    && s.forestry.woodland.order == crate::woodland::Order::Gather
                {
                    ui.feedback =
                        "Woodland assigned to Austain; waits for the current timber trip.";
                    return;
                }
            } else if id == 1 && s.helper_duty == duty {
                s.assign_helper(HelperDuty::Coastal);
            }
        }
        let order = match self {
            Self::Sow => OrderButton::Sow,
            Self::Reap => OrderButton::Reap,
            Self::Shear => OrderButton::Shear,
            Self::Fish => OrderButton::Fish,
            Self::SaltFish => OrderButton::SaltFish,
            Self::BringFood if matches!(id, 1 | 2) => OrderButton::SupplyHome,
            Self::BringFuel if matches!(id, 1 | 2) => OrderButton::SupplyFuel,
            _ => {
                ui.feedback = match self {
                    Self::Woodland if s.toggle_woodland() => {
                        "Woodland order: fell and haul from the nearest reachable woods."
                    }
                    Self::Woodland => {
                        "Woodland order stopped. Any cut timber will still be carried home."
                    }
                    Self::BringFood | Self::BringFuel if s.expansion.can_order_supplies(id) => {
                        let order = if self == Self::BringFood {
                            crate::expansion::SupplyOrder::Food
                        } else {
                            crate::expansion::SupplyOrder::Firewood
                        };
                        if s.expansion.order_supplies(id, order) {
                            "Supply trip queued for this farm. It waits for shared surplus and room at home."
                        } else {
                            "That supply trip is already queued for this resident."
                        }
                    }
                    Self::BringFood if s.homestead.household.request_supply() => {
                        "Food ordered for the second farmstead."
                    }
                    Self::BringFood => "Food is already ordered for the second farmstead.",
                    Self::BringFuel if s.homestead.household.hearth.request() => {
                        "Firewood ordered for the second farmstead."
                    }
                    Self::BringFuel => "Firewood is already ordered for the second farmstead.",
                    Self::CollectEgg if s.expansion.local_egg_order(id, false) => {
                        "Egg collection ordered for this household."
                    }
                    Self::FeedHens if s.expansion.local_egg_order(id, true) => {
                        "Hen feeding ordered for this household."
                    }
                    Self::DonateFood if s.expansion.order_gift(id, Site::Lind) => {
                        "Food gift queued: needs two own grain sacks and a free adult. They will walk to Lind and back."
                    }
                    Self::DonateAlva if s.expansion.order_gift(id, Site::Alva) => {
                        "Food gift queued: needs two own grain sacks and a free adult. They will walk to Alva and back."
                    }
                    Self::DonateFood | Self::DonateAlva => "A gift is already queued or away.",
                    Self::CancelGift if s.expansion.cancel_gift(id) => {
                        "Queued food gift cancelled. No grain was taken."
                    }
                    Self::CancelGift => "The gift has already started travelling.",
                    Self::AcquireGeese if s.expansion.order_geese(id) => {
                        "Geese ordered; the selected adult will pay real surplus timber and lead two birds to their own yard."
                    }
                    Self::AcquireGeese => "No clear goose yard or geese are already ordered.",
                    Self::AcquireGoat if s.expansion.order_goat(id) => {
                        "Goat ordered; the selected adult will pay real surplus timber and lead it to a browsing yard."
                    }
                    Self::AcquireGoat => "No clear goat yard or a goat is already ordered.",
                    Self::MilkOwnGoat if s.expansion.order_goat_milk(id) => {
                        "Goat milking queued; waits for readiness and pantry room."
                    }
                    Self::MilkOwnGoat => "Own goat is already ordered for milking.",
                    Self::AcquirePig if s.expansion.order_pig(id) => {
                        "Pig ordered; the selected adult will pay real surplus timber and lead it to its own rooting yard."
                    }
                    Self::AcquirePig => {
                        "No clear pig yard or the household already has a pig ordered."
                    }
                    Self::AcquireCow if s.expansion.order_cow(id) => {
                        "Cow ordered; the selected adult will pay real surplus timber and lead it to the household pasture."
                    }
                    Self::AcquireCow => {
                        "No clear cow pasture or the household already has a cow ordered."
                    }
                    Self::MilkOwnCow if s.expansion.order_milk(id) => {
                        "Own milking queued; the selected adult waits for a ready cow and pantry room."
                    }
                    Self::MilkOwnCow => "Own cow is already ordered for milking.",
                    Self::FetchWater if s.expansion.order_water(id) => {
                        if id == crate::dairy::MILKER {
                            if let Some(d) = &mut s.dairy {
                                d.cancel_queued_trip();
                            }
                        }
                        "Water trip queued; the resident will fetch an empty bucket and bring it home filled."
                    }
                    Self::FetchWater => {
                        "This resident already has a water trip queued or underway."
                    }
                    Self::AcquireSheep if s.expansion.order_sheep(id) => {
                        "Sheep ordered; the selected adult will pay real surplus timber and lead them home."
                    }
                    Self::AcquireSheep => {
                        "No clear pasture or this farm already has sheep ordered."
                    }
                    Self::ShearOwn if s.expansion.order_shear_own(id) => {
                        "Own shearing queued; the selected adult will carry the clipped wool home."
                    }
                    Self::ShearOwn => "No unclaimed fleece or the flock is already ordered.",
                    Self::AcquireHens if s.expansion.order_hens(id) => {
                        "Hens ordered; this adult brings a real surplus timber payment to the booth."
                    }
                    Self::AcquireHens => "No clear hen yard or household already has hens ordered.",
                    Self::CollectEgg
                        if id == crate::poultry::CHILD
                            && s.poultry.as_mut().is_some_and(|p| p.order_collect()) =>
                    {
                        "Egg collection ordered; waits for a nest egg and pantry room."
                    }
                    Self::CollectEgg => "Egg collection is already queued.",
                    Self::FeedHens
                        if id == crate::poultry::CHILD
                            && s.poultry.as_mut().is_some_and(|p| p.order_feed()) =>
                    {
                        "Hen feeding ordered; the child will finish any egg trip first."
                    }
                    Self::FeedHens => {
                        "Feeding is underway or a handful is still at the feeding spot."
                    }
                    Self::MilkCow if s.dairy.as_mut().is_some_and(|d| d.order_trip()) => {
                        "Milking queued for Eilikn; waits for a ready cow and pantry room."
                    }
                    Self::MilkCow => "Eilikn already has a milking trip queued.",
                    Self::HuntLocal => s.expansion.order_hunt(id),
                    Self::WoodlandLocal => s.expansion.order_forestry(id),
                    Self::Hunt if s.hunt.as_mut().is_some_and(|h| h.order_trip()) => {
                        "Hunt queued for Sven; waits for hunting season and an empty game shelf."
                    }
                    Self::Hunt => "Sven already has an outing queued.",
                    Self::ReapOwnField if s.expansion.order_own_harvest(id) => {
                        "Harvest queued for this resident. They wait for ripeness and carry the grain home."
                    }
                    Self::ReapOwnField => {
                        "The field needs a crop that is not already ordered or cut."
                    }
                    Self::SowOwnField if s.expansion.order_own_sowing(id) => {
                        "Sowing queued for this resident. They will carry their own seed in spring or summer."
                    }
                    Self::SowOwnField => {
                        "Sowing needs an idle field with ready seed and no uncollected harvest."
                    }
                    Self::FishBuiltBoat => s.expansion.order_skiff(id),
                    Self::ForgeEquipment if s.expansion.order_equipment(id) => {
                        "Equipment ordered; waits for a spare payment and free smithy."
                    }
                    Self::ForgeEquipment => {
                        "Equipment needs eight occupied homes, an available smithy and store room."
                    }
                    Self::RepeatSmithy => s.expansion.repeat_smithy(id),
                    Self::RepeatBrew => s.expansion.repeat_brewing(id),
                    Self::ServeAle => s.expansion.serve_ale(id),
                    Self::CollectEquipment if s.expansion.order_collect_equipment(id) => {
                        "Equipment collection ordered; the selected adult will collect a real stored crate."
                    }
                    Self::CollectEquipment => "No unclaimed equipment available.",
                    Self::CollectTools if s.expansion.order_collect_tools(id) => {
                        "Tool collection ordered; the selected adult will collect a real stored tray."
                    }
                    Self::CollectTools => "No unclaimed toolkit available.",
                    Self::BuildSmithy | Self::WorkSmithy => {
                        if s.expansion.order_smithy(id, self == Self::WorkSmithy) {
                            if self == Self::WorkSmithy {
                                "Smithy work ordered; waits for a real surplus timber payment."
                            } else {
                                "Shared smithy ordered; waits for spare building timber."
                            }
                        } else {
                            "No clear smithy site or work already ordered."
                        }
                    }
                    Self::BuildBoat | Self::BuildBrewery => {
                        let kind = if self == Self::BuildBoat {
                            crate::expansion::workshops::Trade::Boat
                        } else {
                            crate::expansion::workshops::Trade::Brewery
                        };
                        if s.expansion.order_workshop(id, kind) {
                            "Work ordered. Will finish current work and bring spare timber to the workshop."
                        } else {
                            "No clear workshop plot or the job is already ordered."
                        }
                    }
                    Self::WeaveCloth => {
                        if s.expansion.order_weave_cloth(id) {
                            "Weaving queued: the weaver will work with the family's actual yarn."
                        } else {
                            "No finished skein or clear space for the loom."
                        }
                    }
                    Self::SpinWool => {
                        if s.expansion.order_spin_wool(id) {
                            "Spinning queued: the weaver will use the actual prepared wool."
                        } else {
                            "No prepared wool available."
                        }
                    }
                    Self::PrepareWool => {
                        if s.expansion.order_prepare_wool(id, s.flock.craft_location()) {
                            "Wool preparation queued. The weaver will work with the family’s actual clipped wool."
                        } else {
                            "No raw craft wool available."
                        }
                    }
                    Self::GatherCraft
                        if s.expansion
                            .order_supplies(id, crate::expansion::SupplyOrder::CraftWool) =>
                    {
                        "Craft wool trip queued for this specialist; waits for actual clipped wool."
                    }
                    Self::GatherCraft => "That craft wool trip is already queued.",
                    Self::PreserveFish if s.expansion.order_preserving(id) => {
                        "One batch queued for this specialist. The crew must bring two fish and salt."
                    }
                    Self::PreserveFish => {
                        "A specialist already has a batch queued at the shared table."
                    }
                    _ => return,
                };
                return;
            }
        };
        crate::orders::apply(order, ui, s);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    NewHome,
    Expansion(usize),
    Timber,
    Home,
    Resident(u32),
    Boat,
    RemoteFarm(u32),
    RemoteResident(u32),
    GiftDonors(usize),
    AlvaGiftDonors(usize),
    VisitMembers(usize),
    AlvaVisitMembers(usize),
    ToggleVisit(u32, usize),
    StartVisit,
    RequestTax,
    RequestRaid,
    ConfirmRaid,
    CancelVisit,
    Well,
}
#[derive(Resource)]
pub struct Inspection {
    pub subject: Option<Subject>,
    pub details: bool,
    pub claimed_click: bool,
}
impl Default for Inspection {
    fn default() -> Self {
        Self {
            subject: Some(Subject::Home),
            details: false,
            claimed_click: false,
        }
    }
}
impl Inspection {
    fn cycle(&mut self, live_ids: impl Iterator<Item = u32>) {
        self.subject = match self.subject {
            None => Some(Subject::Home),
            Some(Subject::Home | Subject::Resident(_)) => {
                let current = match self.subject {
                    Some(Subject::Resident(id)) => id,
                    _ => 0,
                };
                live_ids
                    .filter(|&id| id > current)
                    .min()
                    .map(Subject::Resident)
                    .or(Some(Subject::Boat))
            }
            Some(
                Subject::Boat
                | Subject::NewHome
                | Subject::Timber
                | Subject::Expansion(_)
                | Subject::RemoteFarm(_)
                | Subject::RemoteResident(_)
                | Subject::GiftDonors(_)
                | Subject::AlvaGiftDonors(_)
                | Subject::VisitMembers(_)
                | Subject::AlvaVisitMembers(_)
                | Subject::ToggleVisit(..)
                | Subject::StartVisit
                | Subject::RequestTax
                | Subject::RequestRaid
                | Subject::ConfirmRaid
                | Subject::CancelVisit
                | Subject::Well,
            ) => None,
        };
    }
    fn panel_height(&self) -> f32 {
        match self.subject {
            Some(Subject::Resident(_)) => RESIDENT_PANEL_HEIGHT,
            Some(Subject::Home | Subject::NewHome) => HOUSEHOLD_PANEL_HEIGHT,
            Some(Subject::Expansion(_)) => EXPANSION_PANEL_HEIGHT,
            Some(
                Subject::RemoteFarm(_) | Subject::VisitMembers(_) | Subject::AlvaVisitMembers(_),
            ) => 510.,
            _ => PANEL_HEIGHT,
        }
    }
    pub(crate) fn over_panel(&self, cursor: Vec2, window: &Window) -> bool {
        if matches!(self.subject, Some(Subject::Resident(_))) {
            let bottom = window.height() - RESIDENT_PANEL_BOTTOM;
            return cursor.y >= bottom - self.panel_height() && cursor.y <= bottom;
        }
        self.subject.is_some()
            && cursor.x >= (window.width() - PANEL_WIDTH - 12.0).max(0.0)
            && cursor.y >= PANEL_TOP
            && cursor.y <= PANEL_TOP + self.panel_height()
    }
}
pub struct InspectionPlugin;
impl Plugin for InspectionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inspection>()
            .init_resource::<PendingInspection>()
            .init_resource::<PendingResidentActions>()
            .init_resource::<OrderState>()
            .add_observer(queue_button)
            .add_observer(queue_resident_action)
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    input.after(CameraInput).before(OrderInput),
                    refresh.after(OrderInput),
                    (refresh_household_links, sync_buttons)
                        .chain()
                        .after(OrderInput),
                    sync_resident_actions.after(OrderInput),
                ),
            );
    }
}
#[derive(Resource, Default)]
struct PendingInspection(Vec<Option<Subject>>);
#[derive(Resource, Default)]
struct PendingResidentActions(Vec<(u32, ResidentAction)>);
#[derive(Component)]
struct ResidentActionRow;
#[derive(Component)]
struct InspectorBody;
#[derive(Component)]
struct ResidentActionsHint;
fn queue_resident_action(
    event: On<Activate>,
    buttons: Query<&ResidentAction>,
    state: Res<Inspection>,
    mut pending: ResMut<PendingResidentActions>,
) {
    if let (Ok(action), Some(Subject::Resident(id))) = (buttons.get(event.entity), state.subject) {
        pending.0.push((id, *action));
    }
}
#[derive(Component, Clone, Copy)]
struct InspectButton(Option<Subject>);
#[derive(Component)]
struct InspectorPanel;
#[derive(Component)]
struct InspectorText;
#[derive(Component)]
struct InspectorNavigation;
#[derive(Component)]
struct HouseholdLinkRow;
#[derive(Component)]
struct HouseholdLink(usize);

fn queue_button(
    event: On<Activate>,
    buttons: Query<&InspectButton>,
    mut pending: ResMut<PendingInspection>,
) {
    if let Ok(button) = buttons.get(event.entity) {
        pending.0.push(button.0);
    }
}
#[derive(bevy::ecs::system::SystemParam)]
struct Controls<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    rig: ResMut<'w, CameraRig>,
}
fn resident_present(id: u32, settlement: &Settlement, workers: &Query<&Worker>) -> bool {
    workers.iter().any(|w| w.id == id)
        || settlement.additional_residents().any(|member| member == id)
}

fn input(
    mut input: Controls,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    workers: Query<&Worker>,
    mut settlement: ResMut<Settlement>,
    mut state: ResMut<Inspection>,
    mut pending: ResMut<PendingInspection>,
    mut resident_actions: ResMut<PendingResidentActions>,
    mut orders: ResMut<OrderState>,
    session: Option<Res<crate::session::Session>>,
) {
    state.claimed_click = false;
    let actions = std::mem::take(&mut pending.0);
    let resident_actions = std::mem::take(&mut resident_actions.0);
    if let Some(Subject::Resident(id)) = state.subject
        && !resident_present(id, &settlement, &workers)
    {
        state.subject = Some(Subject::Home);
    }
    let Ok(window) = windows.single() else { return };
    if !window.focused || session.as_ref().is_some_and(|s| s.blocks_input()) {
        state.claimed_click = true;
        return;
    }
    if input.keys.just_pressed(KeyCode::F2) {
        state.details = !state.details;
    }
    if input.keys.just_pressed(KeyCode::KeyI) {
        state.cycle(
            workers
                .iter()
                .map(|w| w.id)
                .chain(settlement.additional_residents()),
        );
    }
    if !resident_actions.is_empty() {
        for (id, action) in resident_actions {
            if state.subject == Some(Subject::Resident(id)) {
                let w = workers.iter().find(|w| w.id == id);
                action.order(id, &mut settlement, w, &mut orders);
            }
        }
        state.claimed_click = true;
        return;
    }
    let has_actions = !actions.is_empty();
    for subject in actions {
        let remote = settlement
            .remote_family
            .as_ref()
            .is_some_and(|f| f.aftermath.is_none());
        let alva_remote = settlement
            .independent_family(Site::Alva)
            .is_some_and(|f| f.aftermath.is_none());
        match subject {
            Some(Subject::ToggleVisit(id, page))
                if matches!(state.subject, Some(Subject::AlvaVisitMembers(_))) =>
            {
                settlement
                    .expansion
                    .toggle_visit_member_at(id, alva_remote, Site::Alva);
                state.subject = Some(Subject::AlvaVisitMembers(page));
                state.claimed_click = true;
                continue;
            }
            Some(Subject::StartVisit)
                if matches!(state.subject, Some(Subject::AlvaVisitMembers(_))) =>
            {
                if settlement.expansion.start_visit_at(alva_remote, Site::Alva) {
                    state.subject = Some(Subject::RemoteFarm(Site::Alva.id()));
                }
                state.claimed_click = true;
                continue;
            }
            Some(Subject::ToggleVisit(id, page))
                if matches!(state.subject, Some(Subject::VisitMembers(_))) =>
            {
                settlement.expansion.toggle_visit_member(id, remote);
                state.subject = Some(Subject::VisitMembers(page));
                state.claimed_click = true;
                continue;
            }
            Some(Subject::StartVisit)
                if matches!(state.subject, Some(Subject::VisitMembers(_))) =>
            {
                if settlement.expansion.start_visit(remote) {
                    state.subject = Some(Subject::RemoteFarm(crate::remote_farm::ID));
                }
                state.claimed_click = true;
                continue;
            }
            Some(Subject::RequestTax)
                if state.subject == Some(Subject::RemoteFarm(Site::Alva.id())) =>
            {
                if settlement.expansion.request_tax_at(alva_remote, Site::Alva) {
                    state.subject = Some(Subject::AlvaVisitMembers(0));
                }
                state.claimed_click = true;
                continue;
            }
            Some(Subject::RequestTax)
                if matches!(
                    state.subject,
                    Some(Subject::RemoteFarm(crate::remote_farm::ID))
                ) =>
            {
                if settlement.expansion.request_tax(remote) {
                    state.subject = Some(Subject::VisitMembers(0));
                }
                state.claimed_click = true;
                continue;
            }
            Some(Subject::RequestRaid)
                if matches!(
                    state.subject,
                    Some(Subject::RemoteFarm(crate::remote_farm::ID))
                ) =>
            {
                if settlement.expansion.request_raid(remote) {
                    state.subject = Some(Subject::VisitMembers(0));
                }
                state.claimed_click = true;
                continue;
            }
            Some(Subject::ConfirmRaid)
                if matches!(state.subject, Some(Subject::VisitMembers(_))) =>
            {
                if settlement.expansion.confirm_raid(remote) {
                    state.subject = Some(Subject::RemoteFarm(crate::remote_farm::ID));
                }
                state.claimed_click = true;
                continue;
            }
            Some(Subject::CancelVisit) => {
                let site = settlement
                    .expansion
                    .visit_destination()
                    .unwrap_or(Site::Lind);
                // Only the active destination's farm card offers cancellation.
                if state.subject == Some(Subject::RemoteFarm(site.id())) {
                    settlement.expansion.cancel_visit();
                    state.subject = Some(Subject::RemoteFarm(site.id()));
                }
                state.claimed_click = true;
                continue;
            }
            Some(
                Subject::ToggleVisit(..)
                | Subject::StartVisit
                | Subject::RequestTax
                | Subject::RequestRaid
                | Subject::ConfirmRaid,
            ) => continue,
            _ => {}
        }
        if let Some(Subject::Resident(id)) = subject
            && !resident_present(id, &settlement, &workers)
        {
            continue;
        }
        if let Some(Subject::Expansion(slot)) = subject
            && settlement
                .expansion
                .families
                .get(slot)
                .is_none_or(|f| f.phase.visiting())
        {
            continue;
        }
        state.subject = subject;
        state.claimed_click = true;
    }
    if has_actions {
        return;
    }
    if !input.mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let first_person = input.rig.mode == CameraMode::FirstPerson;
    let cursor = if first_person {
        if !input.rig.captured || !input.rig.was_captured {
            return;
        }
        Vec2::new(window.width(), window.height()) * 0.5
    } else {
        let Some(cursor) = window.cursor_position() else {
            return;
        };
        if state.over_panel(cursor, window) {
            state.claimed_click = true;
            return;
        }
        if cursor.y >= window.height() - ORDER_PANEL_HEIGHT - ORDER_PANEL_BOTTOM - 8.0 {
            return;
        }
        cursor
    };
    let Ok((camera, transform)) = camera.single() else {
        return;
    };
    let Ok(ray) = camera.viewport_to_world(transform, cursor) else {
        return;
    };
    if let Some(subject) = pick_subject(ray.origin, *ray.direction, &settlement, workers.iter()) {
        if first_person
            && !matches!(
                subject,
                Subject::Resident(_)
                    | Subject::Home
                    | Subject::NewHome
                    | Subject::Expansion(_)
                    | Subject::RemoteFarm(_)
                    | Subject::RemoteResident(_)
                    | Subject::Well
            )
        {
            return;
        }
        state.subject = Some(subject);
        state.claimed_click = true;
        if first_person {
            input.rig.captured = false;
        }
    }
}
// Conservative axis-aligned footprints; nearest foreground tree wins over inspection.
fn ray_box(origin: Vec3, direction: Vec3, center: Vec3, half: Vec3) -> Option<f32> {
    let mut near = 0.0f32;
    let mut far = f32::INFINITY;
    for axis in 0..3 {
        let offset = center[axis] - origin[axis];
        if direction[axis].abs() < 1e-6 {
            if offset.abs() > half[axis] {
                return None;
            }
            continue;
        }
        let a = (offset - half[axis]) / direction[axis];
        let b = (offset + half[axis]) / direction[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return None;
        }
    }
    Some(near)
}
fn pick_subject<'a>(
    origin: Vec3,
    direction: Vec3,
    s: &Settlement,
    workers: impl Iterator<Item = &'a Worker>,
) -> Option<Subject> {
    let mut hits = Vec::new();
    for worker in workers {
        if let Some(distance) = ray_box(
            origin,
            direction,
            Vec3::new(worker.position.x, 1.0, worker.position.y),
            Vec3::new(0.4, 0.85, 0.4),
        ) {
            hits.push((Subject::Resident(worker.id), distance));
        }
    }
    if let Some(dairy) = &s.dairy {
        let p = s
            .expansion
            .water_pose(crate::dairy::MILKER)
            .map_or(dairy.milker.position, |p| p.position);
        if let Some(distance) = ray_box(
            origin,
            direction,
            Vec3::new(p.x, crate::landscape::height(p) + 0.79, p.y),
            Vec3::new(0.30, 0.78, 0.30),
        ) {
            hits.push((Subject::Resident(crate::dairy::MILKER), distance));
        }
    }
    if let Some(poultry) = &s.poultry {
        let p = poultry.child.position;
        if let Some(distance) = ray_box(
            origin,
            direction,
            Vec3::new(p.x, crate::landscape::height(p) + 0.48, p.y),
            Vec3::new(0.26, 0.50, 0.26),
        ) {
            hits.push((Subject::Resident(crate::poultry::CHILD), distance));
        }
    }
    if let Some(child) = crate::settlers::carried_child(s) {
        if let Some(distance) = ray_box(
            origin,
            direction,
            child.translation,
            Vec3::new(0.19, 0.27, 0.15),
        ) {
            hits.push((Subject::Resident(crate::settlers::HOME_TWO_BORN), distance));
        }
    }
    for id in s
        .home_two_family_ids()
        .chain(s.expansion.residents())
        .chain([crate::hunting::HUNTER])
    {
        if let Some(pose) = crate::settlers::pose(s, id) {
            let p = pose.position;
            let half = pose.scale * 0.78;
            if let Some(distance) = ray_box(
                origin,
                direction,
                Vec3::new(
                    p.x,
                    s.expansion
                        .skiff_floor(id, 0.)
                        .unwrap_or_else(|| crate::landscape::height(p))
                        + half,
                    p.y,
                ),
                Vec3::new(0.35, half, 0.35),
            ) {
                hits.push((Subject::Resident(id), distance));
            }
        }
    }
    if let Some(distance) = ray_box(
        origin,
        direction,
        Vec3::new(2., 1.6, 0.),
        Vec3::new(1.85, 1.45, 2.55),
    ) {
        hits.push((Subject::Home, distance));
    }
    if let Some(distance) = ray_box(
        origin,
        direction,
        Vec3::new(crate::homestead::CENTER.x, 1.2, crate::homestead::CENTER.y),
        Vec3::new(1.5, 1.2, 2.0),
    ) {
        hits.push((Subject::NewHome, distance));
    }
    for (slot, family) in s.expansion.families.iter().enumerate() {
        if !family.phase.visiting() {
            let at = crate::expansion::SITES[slot];
            if let Some(distance) = ray_box(
                origin,
                direction,
                Vec3::new(at.x, crate::landscape::height(at) + 1.0, at.y),
                Vec3::new(1.5, 1.0, 2.0),
            ) {
                hits.push((Subject::Expansion(slot), distance));
            }
        }
    }
    let well = crate::expansion::water::CENTER;
    if let Some(distance) = ray_box(
        origin,
        direction,
        Vec3::new(well.x, crate::landscape::height(well) + 0.87, well.y),
        Vec3::new(0.69, 0.87, 0.69),
    ) {
        hits.push((Subject::Well, distance));
    }
    for site in crate::remote_farm::Site::ALL {
        if let Some(f) = s.independent_family(site) {
            for id in site.members() {
                let Some(pose) = f.pose(id) else {
                    continue;
                };
                let p = pose.position;
                let half = pose.scale * 0.78;
                if let Some(distance) = ray_box(
                    origin,
                    direction,
                    Vec3::new(p.x, crate::landscape::height(p) + half, p.y),
                    Vec3::new(0.30, half, 0.30),
                ) {
                    hits.push((Subject::RemoteResident(id), distance));
                }
            }
        }
        if let Some(distance) = ray_box(
            origin,
            direction,
            site.inspect_center(),
            site.inspect_half(),
        ) {
            hits.push((Subject::RemoteFarm(site.id()), distance));
        }
    }
    if s.voyage.visible() {
        let p = s.voyage.position();
        if let Some(distance) = ray_box(
            origin,
            direction,
            Vec3::new(p.x, 0.8, p.y),
            Vec3::new(2.1, 1.0, 0.8),
        ) {
            hits.push((Subject::Boat, distance));
        }
    }
    let hit = hits.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    if crate::orders::pick_tree_hit(origin, direction, s)
        .is_some_and(|(_, distance)| distance <= hit.1)
    {
        return None;
    }
    if matches!(hit.0, Subject::RemoteFarm(_) | Subject::RemoteResident(_))
        && crate::remote_farm::trees().any(|(_, p, h)| {
            ray_box(
                origin,
                direction,
                Vec3::new(p.x, crate::landscape::height(p) + h * 0.5, p.y),
                Vec3::new(h * 0.20, h * 0.5, h * 0.20),
            )
            .is_some_and(|distance| distance < hit.1)
        })
    {
        return None;
    }
    Some(hit.0)
}
fn cargo(worker: &Worker, s: &Settlement) -> String {
    if let Some(cargo) = s.expansion.smithy_cargo_label(worker.id) {
        return cargo;
    }
    for (slot, label) in [
        (worker.carrying, "timber"),
        (worker.carrying_grain, "grain sack"),
        (worker.carrying_wool, "wool bundle"),
        (worker.carrying_salt, "salt pouch"),
    ] {
        if let Some(slot) = slot {
            return format!("{label} #{}", slot + 1);
        }
    }
    if let Some(slot) = worker.carrying_fish {
        if slot == crate::fishing::FRESH_SLOT {
            return "Fresh fish for the home".into();
        }
        let kind = if s.fishery.fish[slot] == FishLocation::CarriedRaw {
            "raw"
        } else {
            "salted"
        };
        return format!("{kind} fish #{}", slot + 1);
    }
    if s.farm.seeds == crate::farming::SeedLocation::Carried && worker.id == 1 {
        return "seed batch".into();
    }
    "empty hands".into()
}
fn worker_job(w: &Worker) -> &'static str {
    if w.fresh_fishing_trip() {
        match w.task {
            Task::Coastal(C::RowOut) => return "Rowing farther out for fresh fish",
            Task::Coastal(C::FishingAfloat) => return "Fishing farther offshore",
            Task::Coastal(
                C::ReturningFresh | C::StoringFresh | C::ToFishHome | C::UnloadingMeal,
            ) => return "Carrying fresh fish home",
            _ => {}
        }
    }
    job(w.task)
}
fn job(task: Task) -> &'static str {
    match task {
        Task::Idle => "Resting / waiting for work",
        Task::BoothSupport(phase) => phase.label(),
        Task::ToCrewRest => "Returning to coastal rest spot",
        Task::Coastal(task) => match task {
            C::ToExportPile => "Walking to shore booth's wool",
            C::LoadingExportWool => "Picking up paid wool",
            C::ToBoat => "Carrying wool to the landing",
            C::UnloadingExportWool => "Loading wool aboard",
            C::ReturnFromBoat => "Returning from the landing",
            C::ToFishingSpot | C::ToFishingPier => "Walking to the fishing boat",
            C::BoardFishingBoat => "Boarding the fishing boat",
            C::RowOut => "Rowing out to fish",
            C::FishingAfloat => "Fishing from the rowboat",
            C::RowBack => "Rowing home with the catch",
            C::LandCatch => "Bringing the catch ashore",
            C::Fishing => "Catching fish at the shore",
            C::LoadingFresh => "Picking up fresh catch",
            C::ReturningFresh => "Carrying raw fish to storage",
            C::StoringFresh => "Storing raw fish",
            C::ToBrineStore => "Collecting salt for salting",
            C::LoadingBrineSalt => "Picking up salting salt",
            C::ToTableWithSalt => "Carrying salt to the table",
            C::DepositSalt => "Putting salt on the table",
            C::BackForRaw => "Collecting raw fish",
            C::LoadingRaw => "Picking up raw fish",
            C::ToTableWithRaw => "Carrying raw fish to the table",
            C::DepositRaw => "Putting fish on the table",
            C::Salting => "Salting a two-fish batch",
            C::LoadingPreserved => "Picking up salted fish",
            C::BackWithPreserved => "Carrying salted fish to storage",
            C::StoringPreserved => "Storing salted fish",
            C::ToPickPreserved => "Returning for salted fish",
            C::ToMealStore => "Collecting salted fish for home",
            C::LoadingMeal => "Picking up a fish ration",
            C::ToFishHome => "Carrying salted fish home",
            C::UnloadingMeal => "Delivering fish to home",
        },
        Task::FromWoodland => "Returning from the woods",
        Task::ToTree => "Walking to a tree",
        Task::Felling => "Felling a tree",
        Task::ToPlant => "Walking to the planting plot",
        Task::Planting => "Planting the next timber crop",
        Task::ToLog => "Collecting timber",
        Task::Loading => "Picking up timber",
        Task::ToStockpile => "Carrying timber to storage",
        Task::Unloading => "Storing timber",
        Task::ToSite => "Walking to the timber rack",
        Task::Installing => "Installing rack timber",
        Task::Assembling => "Finishing the timber rack",
        Task::ToFarmGateway | Task::ToField => "Walking to the field",
        Task::LoadingSeeds => "Collecting seed batch",
        Task::ToSeedStore => "Collecting grain for seed",
        Task::PreparingSeeds => "Preparing next seed batch",
        Task::Sowing => "Sowing the field",
        Task::Reaping => "Reaping ripe crops",
        Task::LoadingGrain => "Picking up harvested grain",
        Task::DeliveringGrain => "Carrying grain to storage",
        Task::StoringGrain => "Storing grain",
        Task::FromField => "Returning from the field",
        Task::ToPastureGateway | Task::ToPastureEdge | Task::ToPasture | Task::ToSheep => {
            "Walking into the pasture"
        }
        Task::Shearing => "Shearing a sheep",
        Task::ToWool => "Collecting clipped wool",
        Task::LoadingWool => "Picking up clipped wool",
        Task::FromPasture | Task::FromPastureEdge => "Leaving the pasture",
        Task::DeliveringWool => "Carrying wool to storage",
        Task::StoringWool => "Storing wool",
        Task::ToFoodStore => "Collecting grain for home",
        Task::LoadingFood => "Picking up grain ration",
        Task::ToHome => "Carrying grain home",
        Task::UnloadingFood => "Delivering grain to home",
        Task::FromHome => "Returning from home",
        Task::ToFuelStore => "Collecting stored firewood",
        Task::LoadingFuel => "Picking up firewood",
        Task::ToFuelHome => "Carrying firewood home",
        Task::UnloadingFuel => "Delivering home firewood",
        Task::ToTradeStore => "Collecting wool for barter",
        Task::LoadingTradeWool => "Picking up barter wool",
        Task::ToTrader => "Carrying wool to shore booth",
        Task::ToCollectPaidSalt => "Fetching paid salt from the shared shelf",
        Task::NewHome(_, _) => "Working for the second farmstead",
        Task::HandingTradeWool => "Paying wool for salt",
        Task::LoadingSalt => "Picking up paid salt",
        Task::FromTrader => "Returning from shore booth",
        Task::StoringSalt => "Storing imported salt",
    }
}
fn resident_header(s: &Settlement, id: u32, status: &str) -> String {
    let name = s.people.get(id).map_or("Resident", |p| p.name.as_str());
    let age = s
        .people
        .get(id)
        .map_or_else(|| "unknown".into(), |p| p.age(s.calendar.year).to_string());
    let mut text = format!("{name} (#{id})\nAge: {age} | {status}");
    if id == 1 && s.booth_supported() {
        text.push_str("\nStanding at the shore booth: Patron");
    }
    if let Some(person) = s.people.get(id) {
        if let Some(spouse) = person.spouse.and_then(|id| s.people.get(id)) {
            let _ = write!(text, "\nSpouse: {}", spouse.name);
        }
        let siblings = s
            .people
            .siblings_of(id)
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>();
        let parents = s
            .people
            .parents_of(id)
            .map(|(_, p)| p.name.as_str())
            .collect::<Vec<_>>();
        let children = s
            .people
            .children_of(id)
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>();
        for (names, singular, plural) in [
            (siblings, "Sibling", "Siblings"),
            (parents, "Parent", "Parents"),
            (children, "Child", "Children"),
        ] {
            if !names.is_empty() {
                let label = if names.len() == 1 { singular } else { plural };
                let _ = write!(text, "\n{label}: {}", names.join(", "));
            }
        }
    }
    text
}

fn append_deeds(text: &mut String, person: Option<&crate::people::Person>) {
    let deeds = person.map_or(&[][..], |p| p.deeds.as_slice());
    if deeds.is_empty() {
        text.push_str("\n\nNo deeds recorded yet");
    } else {
        let _ = write!(text, "\n\nRecent deeds ({})", deeds.len());
        for deed in deeds.iter().rev().take(2) {
            let _ = write!(
                text,
                "\nY{} {}: {}",
                deed.date.year,
                deed.date.season().label(),
                deed.kind.label(),
            );
        }
    }
}

fn description(subject: Subject, s: &Settlement, workers: &[&Worker]) -> String {
    match subject {
        Subject::Well => {
            let (drawn, trips, waiting) = s.expansion.well_summary();
            format!(
                "VILLAGE WELL\nRenewable water | {drawn} buckets drawn\nResidents on trips: {trips}\nWaiting their turn: {waiting}\nF8: household routines {}\nSelect Eilikn or a settled farmstead partner for Fetch water.",
                if s.household_routine { "ON" } else { "OFF" }
            )
        }
        Subject::RemoteFarm(id) => {
            let Some(site) = crate::remote_farm::Site::from_id(id) else {
                return "Unknown inland site".into();
            };
            let header = format!(
                "{}\nIndependent farm | Site {}\n{:.0} m from your first home",
                site.name(),
                id,
                site.center().distance(Vec2::new(2., 0.))
            );
            if let Some(f) = s.independent_family(site) {
                if !site.is_lind() {
                    return format!(
                        "{header}\nArvid, Ragna and Disa\nRelations: {}\nField: {} | Harvests: {}\nOwn pantry: {}/3 sacks\nMeals: {} | Missed: {}\nGift: {} stored / {} eaten\n{}\n{}\n{}",
                        s.expansion.relationship(f),
                        f.farm.phase.label(),
                        f.farm.harvests,
                        f.pantry(),
                        f.meals,
                        f.missed,
                        f.gift_stock(),
                        f.gift_meals(),
                        s.expansion.journey_summary(s, site),
                        s.expansion.visit_summary(s, site),
                        s.expansion.tax_summary(site)
                    );
                }
                if let Some(a) = &f.aftermath {
                    return format!(
                        "{header}\nHOME LOST | Y{} {}\nTorsten died. Sigrid and Yrsa survive.\nRelations: broken\n{}\n{} grain sacks and {} gifts inaccessible.\nNo active crops or food production.\nNo further expeditions until recovery.\n{}\n{}",
                        a.date.year,
                        a.date.season().label(),
                        if a.elapsed < crate::remote_farm::family::AFTERMATH_SECONDS {
                            "Smoke rising from the ruins"
                        } else {
                            "Charred ruins remain"
                        },
                        a.unavailable_grain,
                        a.unavailable_gifts,
                        s.expansion.visit_summary(s, site),
                        s.expansion.tax_summary(site)
                    );
                }
                format!(
                    "{header}\nTorsten, Sigrid and Yrsa\nRelations: {}\nField: {} | Harvests: {}\nOwn pantry: {}/3 sacks\nGift: {} stored / {} eaten\nMeals: {} | Missed: {}\n{}\n{}\n{}",
                    s.expansion.relationship(f),
                    f.farm.phase.label(),
                    f.farm.harvests,
                    f.pantry(),
                    f.gift_stock(),
                    f.gift_meals(),
                    f.meals,
                    f.missed,
                    s.expansion.journey_summary(s, site),
                    s.expansion.visit_summary(s, site),
                    s.expansion.tax_summary(site)
                )
            } else {
                format!(
                    "{header}\nNot a player household.\nFamily becomes active when time resumes."
                )
            }
        }
        Subject::VisitMembers(page) | Subject::AlvaVisitMembers(page) => {
            let alva = matches!(subject, Subject::AlvaVisitMembers(_));
            let site = if alva { Site::Alva } else { Site::Lind };
            let available = s
                .independent_family(site)
                .is_some_and(|f| f.aftermath.is_none());
            if !s.expansion.visit_editable_at(available, site) {
                return "This group selection is no longer available. Return to the farm card."
                    .into();
            }
            let ids = if s.expansion.visit_destination() == Some(site) {
                s.expansion.visit_members()
            } else {
                vec![]
            };
            let names = ids
                .iter()
                .filter_map(|id| s.people.get(*id).map(|p| p.name.as_str()))
                .collect::<Vec<_>>()
                .join(", ");
            let (title, purpose) = if s.expansion.raid_requested() {
                (
                    "RAID LIND FARM",
                    "Permanent loss of life and home. Survivors will lose their food and livelihood. No loot. Confirm only if you accept this consequence.",
                )
            } else if s.expansion.tax_requested() {
                (
                    "REQUEST TAX",
                    "The farm may refuse: friendship and two own sacks required at pickup. First selected adult carries one sack home only if agreed.",
                )
            } else {
                (
                    if alva {
                        "VISIT ALVA FARM"
                    } else {
                        "VISIT LIND FARM"
                    },
                    "A peaceful visit; no food or equipment changes hands.",
                )
            };
            let eligible = if s.expansion.raid_requested() {
                "equipped settled adults"
            } else {
                "settled adults"
            };
            format!(
                "{title}\nSelect 2-4 {eligible} (page {}).\nChosen {}/4: {}\nThey finish existing work, meet at the trail and walk to {} together.\n{purpose}\nThey are unavailable for chores until home.",
                page + 1,
                ids.len(),
                names,
                if alva { "Alva" } else { "Lind" }
            )
        }
        Subject::ToggleVisit(..)
        | Subject::StartVisit
        | Subject::RequestTax
        | Subject::RequestRaid
        | Subject::ConfirmRaid
        | Subject::CancelVisit => String::new(),
        Subject::GiftDonors(page) => format!(
            "DONATE FOOD TO LIND\nChoose a named adult (page {}).\nThen select Donate food to Lind.\nRequires two own grain sacks; one stays home.\nF8 gathers surplus automatically.\nThis is a real journey, not F10.",
            page + 1
        ),
        Subject::AlvaGiftDonors(page) => format!(
            "DONATE FOOD TO ALVA\nChoose a named adult (page {}).\nThen select Donate food to Alva.\nRequires two own grain sacks; one stays home.\nF8 gathers surplus automatically.\nThey walk the longer inland trail and back.",
            page + 1
        ),
        Subject::RemoteResident(id) => {
            use crate::remote_farm::family::{
                CHILD, GROWER, PARTNER, SECOND_CHILD, SECOND_GROWER, SECOND_PARTNER, name, site_for,
            };
            let Some(site) = site_for(id) else {
                return "Unknown independent resident".into();
            };
            let Some(f) = s.independent_family(site) else {
                return "Independent resident not yet active".into();
            };
            if let Some(a) = &f.aftermath
                && id == GROWER
            {
                return format!(
                    "Torsten (#{id})\nDied at age {} | Y{} {}\nSpouse: Sigrid | Child: Yrsa\nRemembered at Lind farm.\nNo living resident or player orders.",
                    f.age(id, a.date.year),
                    a.date.year,
                    a.date.season().label()
                );
            }
            let Some(pose) = f.pose(id) else {
                return "Unknown independent resident".into();
            };
            let kin = match id {
                GROWER => "Spouse: Sigrid | Child: Yrsa",
                PARTNER if f.aftermath.is_some() => "Late spouse: Torsten | Child: Yrsa",
                PARTNER => "Spouse: Torsten | Child: Yrsa",
                CHILD if f.aftermath.is_some() => "Father: Torsten (deceased) | Mother: Sigrid",
                CHILD => "Parents: Torsten and Sigrid",
                SECOND_GROWER => "Spouse: Ragna | Child: Disa",
                SECOND_PARTNER => "Spouse: Arvid | Child: Disa",
                SECOND_CHILD => "Parents: Arvid and Ragna",
                _ => "",
            };
            format!(
                "{} (#{id})\nAge: {} | {}\n{kin}\nNow: {}\nOwn household pantry: {} sacks\nIndependent resident. No player orders.",
                name(id).unwrap_or("Unknown"),
                f.age(id, s.calendar.year),
                site.name(),
                pose.activity,
                f.pantry()
            )
        }
        Subject::Timber => {
            format!(
                "TIMBER PLANNING\nPriority: {}\nStored {}/{} | unreserved {}\nWoodland: {}\nBuild reserve {} | winter deficit {}\n\nPlot 1: {}\nPlot 2: {}\nPlot 3: {}\n\nZ: start/stop woodland\nM: priority | X: plant\nF: harvest a planted plot\nGrowth pauses in winter.",
                s.forestry.priority.label(),
                s.stored(),
                crate::woodland::TIMBER_CAPACITY,
                s.timber_space(),
                s.forestry.woodland.order.label(),
                s.timber_build_need(),
                s.timber_winter_need(),
                s.plot_status(0),
                s.plot_status(1),
                s.plot_status(2)
            )
        }
        Subject::NewHome => {
            let h = &s.homestead;
            let pantry = crate::homestead::food(s, 2);
            let request =
                s.expansion
                    .arrival_preview(&s.people)
                    .map_or_else(String::new, |preview| {
                        let choices = if s.expansion.can_decline() {
                            "G: welcome | Backspace: decline"
                        } else {
                            "G: welcome"
                        };
                        format!("\nFamily at the path: {preview}\n{choices}")
                    });
            let names = [3]
                .into_iter()
                .chain(s.home_two_family_ids())
                .filter_map(|id| s.people.get(id).map(|p| p.name.as_str()))
                .collect::<Vec<_>>()
                .join(", ");
            let water = s
                .expansion
                .water_status(crate::settlers::HOME_TWO_PARTNER)
                .map_or(String::new(), |v| format!("\n{v}"));
            format!(
                "SECOND FARMSTEAD\nTimber delivered: {} / {}\nBuilt: {}\nResidents: {names}\n\nPantry: {} portions{water}\nFood used: {} | missed: {}\nFirewood: {} | burned: {}\n\nG: order building\nA family moves in when built.{request}",
                s.homestead_timbers(),
                crate::homestead::TIMBER_COST,
                h.complete,
                pantry,
                h.household.food_used,
                h.household.missed_rations,
                s.count(LogLocation::Home(2)),
                h.household.hearth.burned
            )
        }
        Subject::Expansion(slot) => {
            let Some(f) = s.expansion.families.get(slot) else {
                return "No family at this plot.".into();
            };
            let home_id = crate::expansion::id_for(slot);
            let names = s
                .expansion
                .member_ids(slot)
                .into_iter()
                .filter_map(|id| s.people.get(id).map(|p| p.name.as_str()))
                .collect::<Vec<_>>()
                .join(", ");
            let mut details = format!(
                "FARMSTEAD {home_id}\n{names}\n\n{}\nTimber installed: {} / {}",
                f.phase.label(),
                s.count(LogLocation::ExpansionBuilt(home_id)),
                crate::homestead::TIMBER_COST
            );
            if let Some(home) = crate::expansion::stores(&s.expansion, home_id) {
                let grain = s.farm.count(crate::farming::GrainLocation::Home(home_id));
                let fish = s.fishery.count(crate::fishing::FishLocation::Home(home_id));
                let wood = s.count(LogLocation::Home(home_id));
                details.push_str(&format!(
                    "\n\nPantry: {grain} grain / {fish} salted fish / {} fresh / {} game\nFood eaten: {} | missed: {}\nFirewood: {wood} | burned: {}\n{}",
                    s.expansion.skiff_food(home_id), s.expansion.hunt_food(home_id), home.food_used, home.missed_rations, home.hearth.burned,
                    home.hearth.status(s.calendar.season(), wood)
                ));
            }
            let (ale, occasions) = s.expansion.household_ale(home_id);
            if ale > 0 || occasions > 0 {
                let _ = write!(details, "\nAle at home: {ale}/1 | occasions: {occasions}");
            }
            if s.expansion.tax_food(home_id) > 0 {
                details.push_str("\nAgreed tax: 1 grain sack in pantry");
            }
            if let Some(h) = s.expansion.local_herd(slot) {
                if h.owned() {
                    let _ = write!(
                        details,
                        "\nCow milk: {} stored / {} delivered",
                        h.pantry(),
                        h.delivered
                    );
                } else {
                    details.push_str("\nCow ordered");
                }
            }
            if let Some(h) = s.expansion.local_pig(slot) {
                details.push_str(if h.owned() {
                    "\nOwn pig: foraging in yard"
                } else {
                    "\nPig ordered"
                });
            }
            if let Some(h) = s.expansion.local_goat(slot) {
                if h.owned() {
                    let _ = write!(
                        details,
                        "\nGoat milk: {} stored / {} delivered",
                        h.pantry(),
                        h.delivered
                    );
                } else {
                    details.push_str("\nGoat ordered");
                }
            }
            if let Some(h) = s.expansion.local_geese(slot) {
                details.push_str(if h.owned() {
                    "\nOwn geese: two foraging birds"
                } else {
                    "\nGeese ordered"
                });
            }
            if let Some(h) = s.expansion.water_home(slot) {
                let _ = write!(
                    details,
                    "\nWater: {}/{} buckets | {} used",
                    h.stored(),
                    crate::expansion::water::CAPACITY,
                    h.used
                );
            }
            if let Some(p) = s.expansion.local_hens(slot) {
                if let Some(flock) = &p.flock {
                    let _ = write!(
                        details,
                        "\nOwn hens: 2 | {} eggs in pantry | {} gathered",
                        flock.pantry(),
                        flock.delivered
                    );
                } else {
                    details.push_str("\nHens ordered");
                }
            }
            if let Some(p) = s.expansion.local_pasture(slot) {
                if let Some(flock) = &p.flock {
                    let _ = write!(
                        details,
                        "\nOwn sheep: 2 | {} wool stored",
                        flock.count(crate::livestock::WoolLocation::Stored)
                    );
                } else {
                    details.push_str("\nSheep ordered");
                }
            }
            if let Some(field) = &f.field {
                let farm = &field.farm;
                let _ = write!(
                    details,
                    "\nOwn field: {} | {} harvests\nOwn grain: {} in pantry | seed: {:?}",
                    farm.phase.label(),
                    farm.harvests,
                    field.food(home_id),
                    farm.seeds
                );
            }
            details
        }
        Subject::Resident(id) if crate::expansion::member(id).is_some() => {
            let (slot, _) = crate::expansion::member(id).unwrap();
            let (Some(pose), Some(person)) = (crate::settlers::pose(s, id), s.people.get(id))
            else {
                return "Resident unavailable".into();
            };
            let id_home = crate::expansion::id_for(slot);
            let status = if s.expansion.families[slot].phase.visiting() {
                "Visiting family".into()
            } else {
                format!("Household: {id_home}")
            };
            let mut text = resident_header(s, id, &status);
            if let Some(skill) = s.expansion.skill_of(id) {
                let _ = write!(text, "\nSpecialty: {}", skill.label());
            }
            let _ = write!(text, "\n\n{}", pose.activity);
            append_deeds(&mut text, Some(person));
            text
        }
        Subject::Resident(id) if id == crate::hunting::HUNTER => {
            let (Some(h), Some(_)) = (&s.hunt, s.people.get(id)) else {
                return "Resident unavailable".into();
            };
            let cargo = match h.catch {
                crate::hunting::Catch::Carried(i) => format!("game bundle #{i}"),
                _ => "empty hands".into(),
            };
            let header = resident_header(s, id, &format!("Household: {}", s.household.id));
            format!(
                "{header}\nRole: hunting\n\n{}\nCarrying: {cargo}\nBundles brought home: {}",
                h.phase.label(),
                h.delivered
            )
        }
        Subject::Resident(id) if id == crate::dairy::MILKER => {
            let (Some(d), Some(_)) = (&s.dairy, s.people.get(id)) else {
                return "Resident unavailable".into();
            };
            let cargo = match d.milker.slot {
                Some(i) if matches!(d.milk[i], crate::dairy::Milk::Carried(_)) => {
                    format!("milk bucket #{}", i + 1)
                }
                Some(_) => "empty bucket".into(),
                None => "empty hands".into(),
            };
            let cow = d
                .milker
                .cow
                .map_or_else(|| "none".into(), |i| (i + 1).to_string());
            let header = resident_header(s, id, &format!("Household: {}", s.household.id));
            format!(
                "{header}\nRole: tending cattle\n\n{}\nCow: {cow}\nCarrying: {cargo}\nMilk brought home: {}",
                d.milker.phase.label(),
                d.delivered
            )
        }
        Subject::Resident(id) if id == crate::poultry::CHILD => {
            let (Some(p), Some(_)) = (&s.poultry, s.people.get(id)) else {
                return "Resident unavailable".into();
            };
            let held = p
                .child
                .egg
                .filter(|&i| p.eggs[i] == crate::poultry::Egg::Carried);
            let cargo = held.map_or_else(|| "empty basket".into(), |i| format!("egg #{}", i + 1));
            let header = resident_header(s, id, &format!("Household: {}", s.household.id));
            format!(
                "{header}\nRole: household child\n\n{}\nCarrying: {cargo}\nEggs brought home: {}",
                p.child.phase.label(),
                p.delivered
            )
        }
        Subject::Resident(id) if id == crate::settlers::HOME_TWO_BORN => {
            let Some(person) = s.people.get(id) else {
                return "Resident unavailable".into();
            };
            let header = resident_header(s, id, "Household: 2");
            let activity =
                crate::settlers::pose(s, id).map_or("Carried by Ragnhild", |p| p.activity);
            format!(
                "{header}\n\nBorn: Year {} spring\n{activity}",
                person.birth_year
            )
        }
        Subject::Resident(id) if crate::settlers::HOME_TWO_MEMBERS.contains(&id) => {
            let (Some(pose), Some(_)) = (crate::settlers::pose(s, id), s.people.get(id)) else {
                return "Resident unavailable".into();
            };
            let header = resident_header(s, id, "Household: 2");
            let water = s
                .expansion
                .water_status(id)
                .map_or(String::new(), |v| format!("\n{v}"));
            format!("{header}\n\n{}{water}", pose.activity)
        }
        Subject::Resident(id) => {
            let Some(w) = workers.iter().find(|w| w.id == id) else {
                return "Resident unavailable".into();
            };
            let person = s.people.get(id);
            let header = resident_header(s, id, &format!("Household: {}", w.home_id));
            let coastal_owner = s
                .coastal_owner
                .and_then(|id| s.people.get(id))
                .map_or("nobody", |p| p.name.as_str());
            let mut text = format!(
                "{header}\nRole: {}\n\n{}\nCarrying: {}\n\nCoastal work held by: {coastal_owner}",
                if w.role == crate::simulation::WorkerRole::Coastal {
                    "household helper"
                } else if w.home_id == 2 {
                    "household 2 food and fuel provider"
                } else {
                    "founder / general work"
                },
                s.expansion
                    .smithy_pose(id)
                    .map_or_else(|| worker_job(w), |p| p.activity),
                cargo(w, s),
            );
            append_deeds(&mut text, person);
            text
        }
        Subject::Home => {
            let id = s.household.id;
            let grain = s.farm.count(GrainLocation::Home(id));
            let fish = s.fishery.count(FishLocation::Home(id));
            let eggs = s.poultry.as_ref().map_or(0, |p| p.pantry());
            let fresh_text = s.fishery.fresh.as_ref().map_or(String::new(), |f| {
                format!(
                    "\nFresh fish: {} in pantry | {} caught | {} eaten | {}",
                    f.pantry(),
                    f.caught,
                    f.eaten,
                    if f.ordered {
                        "P to pause"
                    } else {
                        "P to resume"
                    }
                )
            });
            let poultry_text = s.poultry.as_ref().map_or(String::new(), |p| {
                format!("\nEggs: {eggs} in pantry | {} gathered", p.delivered)
            });
            let dairy_text = s.dairy.as_ref().map_or(String::new(), |d| {
                format!(
                    "\nMilk: {} in pantry | {} brought home",
                    d.pantry(),
                    d.delivered
                )
            });
            let water_text = s
                .expansion
                .water_home(crate::expansion::water::FIRST_HOME)
                .map_or(String::new(), |h| {
                    format!(
                        "\nWater: {}/{} buckets | {} used",
                        h.stored(),
                        crate::expansion::water::CAPACITY,
                        h.used
                    )
                });
            let game = s.hunt.as_ref().map_or(0, |h| h.pantry());
            let hunt_text = s.hunt.as_ref().map_or(String::new(), |h| {
                format!("\nGame: {game} in pantry | {} brought home", h.delivered)
            });
            format!(
                "HOUSEHOLD {id}\nResidents: {}\n{}\n\nPantry: {grain} grain / {fish} salted fish{fresh_text}{poultry_text}{dairy_text}{hunt_text}{water_text}\nFood used: {} | missed: {}\nNext ration: {}\n\nOwned firewood: {} / 3\nBurned: {} | missed: {}\n{}\nH: supply food | K: supply fuel",
                workers.iter().filter(|w| w.home_id == id).count() + s.chore_residents().count(),
                s.household.status(
                    grain
                        + fish
                        + eggs
                        + game
                        + s.fishery.fresh_pantry()
                        + s.dairy.as_ref().map_or(0, |d| d.pantry())
                ),
                s.household.food_used,
                s.household.missed_rations,
                if s.household.started {
                    format!("{:.0}s", s.household.next_use())
                } else {
                    "after first delivery".into()
                },
                s.count(LogLocation::Home(id)),
                s.household.hearth.burned,
                s.household.hearth.missed,
                s.household
                    .hearth
                    .status(s.calendar.season(), s.count(LogLocation::Home(id)))
            )
        }
        Subject::Boat => {
            let mut text = format!(
                "WOOL COLLECTION BOAT\n{}\nVisiting sailors: {}\n\nCollection manifest",
                s.collection_status(),
                if s.voyage.visible() {
                    "2 aboard"
                } else {
                    "off scene"
                }
            );
            for (i, location) in s.flock.wool.iter().enumerate() {
                let label = match location {
                    WoolLocation::Fleece => "not yet clipped",
                    WoolLocation::Ground => "in pasture",
                    WoolLocation::Stored => "shared storage",
                    WoolLocation::Trader => "paid at shore booth",
                    WoolLocation::Carried => "resident carrying",
                    WoolLocation::Aboard => "aboard",
                    WoolLocation::Exported => "exported",
                };
                text.push_str(&format!("\nWool #{}: {label}", i + 1));
            }
            text.push_str(&format!(
                "\n\nSalt: {} stored / {} used\nU: request collection",
                s.barter.count(SaltLocation::Stored),
                s.barter.count(SaltLocation::Consumed)
            ));
            use crate::livestock::CraftLocation;
            match s.flock.craft_location() {
                Some(CraftLocation::Ground | CraftLocation::Reserved(_)) => {
                    text.push_str("\nCraft wool: separate, at sheepfold")
                }
                Some(CraftLocation::Carried(id)) => {
                    text.push_str(&format!("\nCraft wool: on way to farm {id}"))
                }
                Some(CraftLocation::Home(id)) => text.push_str(&format!(
                    "\nCraft wool: {} at farm {id}",
                    if s.expansion.wool_woven() {
                        "woven cloth"
                    } else if s.expansion.wool_spun() {
                        "spun yarn"
                    } else if s.expansion.wool_prepared() {
                        "prepared"
                    } else {
                        "raw"
                    }
                )),
                None => {}
            }
            text
        }
    }
}
fn setup(mut commands: Commands) {
    commands
        .spawn((
            InspectorPanel,
            Node {
                position_type: PositionType::Absolute,
                right: px(12),
                top: px(PANEL_TOP),
                width: px(PANEL_WIDTH),
                height: px(PANEL_HEIGHT),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.10, 0.10, 0.94)),
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    InspectorNavigation,
                    Node {
                        column_gap: px(2),
                        row_gap: px(3),
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    },
                ))
                .with_children(|nav| {
                    for (label, subject) in [
                        ("Home", Some(Subject::Home)),
                        ("H2", Some(Subject::NewHome)),
                        ("R1", Some(Subject::Resident(1))),
                        ("R2", Some(Subject::Resident(2))),
                        ("R3", Some(Subject::Resident(3))),
                        ("R4", Some(Subject::Resident(crate::poultry::CHILD))),
                        ("R5", Some(Subject::Resident(crate::dairy::MILKER))),
                        ("Hunt", Some(Subject::Resident(crate::hunting::HUNTER))),
                        ("Boat", Some(Subject::Boat)),
                        ("Close", None),
                        ("H3", Some(Subject::Expansion(0))),
                        ("H4", Some(Subject::Expansion(1))),
                        ("H5", Some(Subject::Expansion(2))),
                        ("H6", Some(Subject::Expansion(3))),
                        ("H7", Some(Subject::Expansion(4))),
                        ("H8", Some(Subject::Expansion(5))),
                        ("H9", Some(Subject::Expansion(6))),
                        ("H10", Some(Subject::Expansion(7))),
                    ] {
                        nav.spawn((
                            Button,
                            ActivateOnPress,
                            Hovered::default(),
                            InspectButton(subject),
                            Node {
                                padding: UiRect::axes(px(2), px(5)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.25, 0.28, 0.23)),
                        ))
                        .with_children(|button| {
                            button.spawn((
                                Text::new(label),
                                TextFont {
                                    font_size: px(15).into(),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        });
                    }
                });
            panel
                .spawn((
                    HouseholdLinkRow,
                    Node {
                        display: Display::None,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: px(5),
                        row_gap: px(4),
                        ..default()
                    },
                ))
                .with_children(|row| {
                    for index in 0..HOUSEHOLD_LINKS {
                        row.spawn((
                            HouseholdLink(index),
                            InspectButton(None),
                            Button,
                            ActivateOnPress,
                            Hovered::default(),
                            Node {
                                padding: UiRect::axes(px(7), px(5)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.25, 0.28, 0.23)),
                        ))
                        .with_children(|button| {
                            button.spawn((
                                Text::new(""),
                                TextFont {
                                    font_size: px(15).into(),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                            ));
                        });
                    }
                });
            panel
                .spawn((
                    InspectorBody,
                    Node {
                        column_gap: px(18),
                        ..default()
                    },
                ))
                .with_children(|body| {
                    body.spawn((
                        InspectorText,
                        Text::new(""),
                        TextFont {
                            font_size: px(15).into(),
                            ..default()
                        },
                        TextColor(Color::srgb(0.96, 0.94, 0.84)),
                        Node::default(),
                    ));
                    body.spawn((
                        ResidentActionRow,
                        Node {
                            display: Display::None,
                            flex_direction: FlexDirection::Column,
                            row_gap: px(7),
                            width: percent(47),
                            ..default()
                        },
                    ))
                    .with_children(|menu| {
                        menu.spawn((
                            ResidentActionsHint,
                            Text::new("Chores"),
                            TextFont {
                                font_size: px(17).into(),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                        ));
                        menu.spawn(Node {
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: px(4),
                            row_gap: px(4),
                            ..default()
                        })
                        .with_children(|row| {
                            for action in ResidentAction::ALL {
                                row.spawn((
                                    action,
                                    Button,
                                    ActivateOnPress,
                                    Hovered::default(),
                                    Node {
                                        padding: UiRect::axes(px(8), px(6)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.27, 0.31, 0.23)),
                                ))
                                .with_children(|button| {
                                    button.spawn((
                                        Text::new(action.label()),
                                        TextFont {
                                            font_size: px(15).into(),
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                });
                            }
                        });
                    });
                });
        });
}
fn resident_home(s: &Settlement, id: u32, worker: Option<&Worker>) -> Option<u32> {
    if let Some(worker) = worker {
        return Some(worker.home_id);
    }
    if crate::settlers::HOME_TWO_MEMBERS.contains(&id) || id == crate::settlers::HOME_TWO_BORN {
        Some(2)
    } else if [
        crate::poultry::CHILD,
        crate::dairy::MILKER,
        crate::hunting::HUNTER,
    ]
    .contains(&id)
    {
        Some(1)
    } else {
        let (slot, _) = crate::expansion::member(id)?;
        let family = s.expansion.families.get(slot)?;
        (!family.phase.visiting()).then_some(slot as u32 + 3)
    }
}

fn resident_card(id: u32, s: &Settlement, crew: &[&Worker]) -> String {
    let details = description(Subject::Resident(id), s, crew);
    let worker = crew.iter().copied().find(|w| w.id == id);
    let home = resident_home(s, id, worker);
    let household = home.and_then(|id| match id {
        1 => Some(&s.household),
        2 => Some(&s.homestead.household),
        id => crate::expansion::stores(&s.expansion, id),
    });
    let mut lines = details.lines();
    let mut text = lines.next().unwrap_or("").to_owned();
    if let Some(age) = lines.next() {
        let _ = write!(text, "\n{age}");
        if let Some(role) = lines.clone().find(|line| line.starts_with("Role:")) {
            let _ = write!(text, " | {role}");
        }
    }
    if let Some(h) = household {
        let condition = if h.hungry {
            "household hungry"
        } else if crate::homestead::food(s, h.id) > 0 {
            "food at home"
        } else {
            "pantry empty"
        };
        let _ = write!(text, "\nWellbeing: {condition}");
    }
    let family: Vec<_> = lines
        .clone()
        .filter(|line| {
            [
                "Spouse:",
                "Sibling:",
                "Siblings:",
                "Parent:",
                "Parents:",
                "Child:",
                "Children:",
            ]
            .iter()
            .any(|tag| line.starts_with(tag))
        })
        .collect();
    if !family.is_empty() {
        let _ = write!(text, "\n{}", family.join("  |  "));
    }
    if let Some(skill) = s.expansion.skill_of(id) {
        let _ = write!(text, "\nSpecialty: {}", skill.label());
    }
    if let Some(standing) = lines
        .clone()
        .find(|line| line.starts_with("Standing:") || line.starts_with("Standing at"))
    {
        let _ = write!(text, "\n{standing}");
    }
    let activity = if let Some(pose) = s.expansion.water_pose(id) {
        Some(pose.activity)
    } else if let Some(pose) = s.expansion.smithy_pose(id) {
        Some(pose.activity)
    } else if let Some(w) = worker {
        Some(worker_job(w))
    } else if id == crate::poultry::CHILD {
        s.poultry.as_ref().map(|p| p.child.phase.label())
    } else if id == crate::dairy::MILKER {
        s.dairy.as_ref().map(|p| p.milker.phase.label())
    } else if id == crate::settlers::HOME_TWO_BORN && crate::settlers::carried_child(s).is_some() {
        Some("Carried by Ragnhild")
    } else {
        crate::settlers::pose(s, id).map(|p| p.activity)
    };
    if let Some(activity) = activity {
        let _ = write!(text, "\nNow: {activity}");
        if let Some(w) = worker {
            let held = cargo(w, s);
            if held != "empty hands" {
                let _ = write!(text, " | Carrying: {held}");
            }
        }
    }
    if id == 2 && s.coastal_assigned && !s.expansion.smithy_active(id) {
        let duty = s.helper_duty;
        let _ = write!(text, "\nAssignment: {}", duty.label());
        if let Some(w) = worker {
            if w.task == Task::Idle && duty != HelperDuty::Coastal {
                let reason = match duty {
                    HelperDuty::Woodland
                        if s.forestry.woodland.order == crate::woodland::Order::Full =>
                    {
                        "timber store full"
                    }
                    HelperDuty::Woodland
                        if s.forestry.woodland.order == crate::woodland::Order::NoRoute =>
                    {
                        "no reachable timber"
                    }
                    HelperDuty::Woodland
                        if s.forestry.woodland.order == crate::woodland::Order::Off =>
                    {
                        "woodland paused"
                    }
                    HelperDuty::Sheep if !s.flock.shearing_pending() => "no fleece ordered",
                    HelperDuty::Fuel if !s.timber_for_fuel() => "waiting for spare timber",
                    HelperDuty::Fuel
                        if s.count(LogLocation::Home(1)) >= s.first_home_fuel_limit() =>
                    {
                        "home fuel rack full"
                    }
                    HelperDuty::Food if !s.first_home_food_room() => "pantry full",
                    HelperDuty::Field
                        if !s.calendar.can_sow()
                            && s.farm.phase == crate::farming::CropPhase::SowOrdered =>
                    {
                        "waiting for sowing season"
                    }
                    _ => "waiting for an available job or shared supplies",
                };
                let _ = write!(text, " ({reason})");
            }
        }
    }
    if id == crate::dairy::MILKER && s.dairy.as_ref().is_some_and(|d| d.trip_queued()) {
        text.push_str("\nQueued: milk a ready cow");
    }
    if id == crate::hunting::HUNTER && s.hunt.as_ref().is_some_and(|h| h.trip_queued()) {
        let when = if s.calendar.season() == crate::calendar::Season::Winter {
            "hunt when winter ends"
        } else {
            "one hunting outing"
        };
        let _ = write!(text, "\nQueued: {when}");
    }
    if let Some(work) = s.expansion.queued_field_work(id, &s.calendar) {
        let _ = write!(text, "\nQueued: {work}");
    }
    if let Some((work, wait)) = s.expansion.queued_supply_work(id, s) {
        let _ = write!(text, "\nQueued: {work}");
        if let Some(reason) = wait {
            let _ = write!(text, " ({reason})");
        }
    }
    let mut owned_animals = Vec::new();
    if let Some(status) = s.expansion.pasture_status(id) {
        if !s.expansion.pasture_active(id) {
            if status == "Own pasture ready" {
                owned_animals.push("sheep");
            } else {
                let _ = write!(text, "\n{status}");
            }
        }
    }
    if let Some(status) = s.expansion.poultry_status(id) {
        if !s.expansion.poultry_active(id) {
            if status == "Own hen yard ready" {
                owned_animals.push("hens");
            } else {
                let _ = write!(text, "\n{status}");
            }
        }
    }
    if let Some(status) = s.expansion.smithy_status(id) {
        if !s.expansion.smithy_active(id) {
            let _ = write!(text, "\n{status}");
        }
    }
    if let Some(inventory) = s.expansion.smithy_inventory(id) {
        let _ = write!(text, "\n{inventory}");
        if s.expansion.has_toolkit(id) {
            text.push_str(" | equipped: faster felling");
        }
    }
    if let Some(inventory) = s.expansion.equipment_inventory(id) {
        let _ = write!(text, "\n{inventory}");
        if s.expansion.has_equipment(id) {
            text.push_str(" | issued");
        }
    }
    if let Some(status) = s.expansion.herd_status(id) {
        if !s.expansion.herd_active(id) {
            if status == "Own cow pasture ready" {
                owned_animals.push("cow");
            } else {
                let _ = write!(text, "\n{status}");
            }
        }
    }
    if let Some(status) = s.expansion.pig_status(id) {
        if !s.expansion.herd_active(id) {
            if status == "Own pig forages and rests" {
                owned_animals.push("pig");
            } else {
                let _ = write!(text, "\n{status}");
            }
        }
    }
    if let Some(status) = s.expansion.goat_status(id) {
        if !s.expansion.herd_active(id) {
            if status == "Own goat browses and grazes" {
                owned_animals.push("goat");
            } else {
                let _ = write!(text, "\n{status}");
            }
        }
    }
    if let Some(status) = s.expansion.goose_status(id) {
        if !s.expansion.herd_active(id) {
            if status == "Own geese forage and rest" {
                owned_animals.push("geese");
            } else {
                let _ = write!(text, "\n{status}");
            }
        }
    }
    if !owned_animals.is_empty() {
        let _ = write!(text, "\nOwn animals: {}", owned_animals.join(", "));
    }
    if let Some(status) = s.expansion.visit_status(id) {
        let _ = write!(text, "\n{status}");
    }
    if let Some(status) = s.expansion.gift_status(id, s) {
        let _ = write!(text, "\n{status}");
    }
    if let Some(status) = s.expansion.water_status(id) {
        let _ = write!(text, "\n{status}");
    }
    if let Some((stored, used)) = home.map(|h| s.expansion.household_ale(h)) {
        if stored > 0 || used > 0 {
            let _ = write!(text, "\nAle at home: {stored}/1 | occasions: {used}");
        }
    }
    if let Some((count, repeat)) = s.expansion.ale_stock(id) {
        let service = s.expansion.ale_home_status(id).is_some_and(|(_, _, on)| on);
        let _ = write!(
            text,
            "\nAle: {count}/{} stored | brew {} | deliver {}",
            crate::expansion::workshops::ALE_CAPACITY,
            if repeat { "ON" } else { "OFF" },
            if service { "ON" } else { "OFF" }
        );
    }
    if let Some(status) = s.expansion.textile_status(id) {
        if !s.expansion.textile_active(id) {
            let _ = write!(text, "\n{status}");
        }
    }
    if let Some(status) = s.expansion.workshop_status(id) {
        if !s.expansion.specialist_active(id) {
            let _ = write!(text, "\n{status}");
        }
    }
    if s.expansion.pending_salting() == Some(id) {
        text.push_str("\nQueued: preserve one batch");
    }
    if let Some(status) = s
        .expansion
        .hunt_status(id, s.calendar.season() == crate::calendar::Season::Winter)
    {
        if !s.expansion.hunt_active(id) {
            let _ = write!(text, "\n{status}");
        }
    }
    if let Some(status) = s.expansion.forestry_status(id) {
        if !s.expansion.forestry_active(id) {
            let _ = write!(text, "\n{status}");
        }
    }
    if let Some(status) = s.expansion.skiff_status(id) {
        if !s.expansion.skiff_active(id) {
            let _ = write!(text, "\n{status}");
        }
    }
    if let Some(p) = s.people.get(id) {
        if let Some(deed) = p.deeds.last() {
            let _ = write!(
                text,
                "\nLast deed: Y{} {}: {}",
                deed.date.year,
                deed.date.season().label(),
                deed.kind.label()
            );
        }
    }
    text
}

fn refresh(
    state: Res<Inspection>,
    s: Res<Settlement>,
    workers: Query<&Worker>,
    rig: Res<CameraRig>,
    mut panels: Query<
        &mut Node,
        (
            With<InspectorPanel>,
            Without<InspectorNavigation>,
            Without<InspectorText>,
        ),
    >,
    mut navigation: Query<
        &mut Node,
        (
            With<InspectorNavigation>,
            Without<InspectorPanel>,
            Without<InspectorText>,
        ),
    >,
    mut text: Query<(&mut Node, &mut Text), With<InspectorText>>,
) {
    let resident = matches!(state.subject, Some(Subject::Resident(_)));
    for mut node in &mut panels {
        node.height = px(state.panel_height());
        node.top = if resident { Val::Auto } else { px(PANEL_TOP) };
        node.bottom = if resident {
            px(RESIDENT_PANEL_BOTTOM)
        } else {
            Val::Auto
        };
        node.left = if resident { px(12) } else { Val::Auto };
        node.width = if resident { Val::Auto } else { px(PANEL_WIDTH) };
        node.display = if state.subject.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    for mut node in &mut navigation {
        // Keep the resident's back link in the header, clear of the growing
        // chore grid. The navigation can wrap without hiding the link.
        node.padding.right = if resident { px(216) } else { px(0) };
        node.display = if rig.mode == CameraMode::Strategy || !rig.captured {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Some(subject) = state.subject {
        let crew: Vec<_> = workers.iter().collect();
        for (mut node, mut text) in &mut text {
            node.width = if resident { percent(49) } else { percent(100) };
            text.0 = match subject {
                Subject::Resident(id) => resident_card(id, &s, &crew),
                _ => description(subject, &s, &crew),
            };
        }
    }
}

fn sync_resident_actions(
    state: Res<Inspection>,
    s: Res<Settlement>,
    rig: Res<CameraRig>,
    workers: Query<&Worker>,
    mut row: Query<&mut Node, (With<ResidentActionRow>, Without<ResidentAction>)>,
    mut buttons: Query<(&ResidentAction, &Hovered, &mut Node, &mut BackgroundColor)>,
    mut hint: Query<&mut Text, With<ResidentActionsHint>>,
) {
    let actor = match state.subject {
        Some(Subject::Resident(id)) if rig.mode == CameraMode::Strategy || !rig.captured => {
            Some((id, workers.iter().find(|w| w.id == id)))
        }
        _ => None,
    };
    let mut any = false;
    for (action, hovered, mut node, mut color) in &mut buttons {
        let allowed = actor.is_some_and(|(id, w)| action.allowed(id, &s, w));
        any |= allowed;
        node.display = if allowed {
            Display::Flex
        } else {
            Display::None
        };
        color.0 = if hovered.get() {
            Color::srgb(0.43, 0.35, 0.16)
        } else {
            Color::srgb(0.27, 0.31, 0.23)
        };
    }
    for mut node in &mut row {
        node.display = if actor.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    for mut text in &mut hint {
        text.0 = if any {
            "Chores"
        } else {
            "No manual chores for this resident yet"
        }
        .into();
    }
}

fn household_links(
    subject: Subject,
    s: &Settlement,
    workers: &[&Worker],
) -> Vec<(String, Subject)> {
    if let Subject::RemoteResident(id) = subject {
        return crate::remote_farm::family::site_for(id)
            .map(|site| {
                vec![(
                    format!("Back to {}", site.name()),
                    Subject::RemoteFarm(site.id()),
                )]
            })
            .unwrap_or_default();
    }
    if subject == Subject::RemoteFarm(crate::remote_farm::SECOND_ID) {
        let site = crate::remote_farm::Site::Alva;
        return s
            .independent_family(site)
            .map(|_| {
                let mut links: Vec<_> = site
                    .members()
                    .into_iter()
                    .map(|id| {
                        (
                            crate::remote_farm::family::name(id).unwrap().into(),
                            Subject::RemoteResident(id),
                        )
                    })
                    .collect();
                if s.expansion
                    .residents()
                    .any(|id| s.expansion.can_order_gift_at(id, s, site))
                {
                    links.push(("Donate food".into(), Subject::AlvaGiftDonors(0)));
                }
                if s.expansion.visit_editable_at(true, site) {
                    links.push((
                        if s.expansion.tax_requested() {
                            "Tax visitors".into()
                        } else {
                            "Group visit".into()
                        },
                        Subject::AlvaVisitMembers(0),
                    ));
                }
                if s.expansion.can_request_tax_at(true, site) {
                    links.push(("Request tax".into(), Subject::RequestTax));
                }
                if s.expansion.visit_destination() == Some(site) && s.expansion.visit_cancelable() {
                    links.push(("Cancel visit".into(), Subject::CancelVisit));
                }
                links
            })
            .unwrap_or_default();
    }
    if matches!(subject, Subject::RemoteFarm(crate::remote_farm::ID))
        && let Some(f) = &s.remote_family
    {
        let mut links: Vec<_> = crate::remote_farm::family::MEMBERS
            .into_iter()
            .map(|id| {
                (
                    if f.aftermath.is_some() && id == crate::remote_farm::family::GROWER {
                        "Torsten (lost)".into()
                    } else {
                        crate::remote_farm::family::name(id).unwrap().into()
                    },
                    Subject::RemoteResident(id),
                )
            })
            .collect();
        if f.aftermath.is_some() {
            return links;
        }
        if s.expansion
            .residents()
            .any(|id| s.expansion.can_order_gift(id, s))
        {
            links.push(("Donate food".into(), Subject::GiftDonors(0)));
        }
        if s.expansion.visit_editable(true) {
            links.push((
                if s.expansion.raid_requested() {
                    "Raid selection".into()
                } else if s.expansion.tax_requested() {
                    "Tax visitors".into()
                } else {
                    "Group visit".into()
                },
                Subject::VisitMembers(0),
            ));
        }
        if s.expansion.can_request_tax(true) {
            links.push(("Request tax".into(), Subject::RequestTax));
        }
        if s.expansion.can_request_raid(true) {
            links.push(("Raid Lind".into(), Subject::RequestRaid));
        }
        if s.expansion.visit_destination() == Some(Site::Lind) && s.expansion.visit_cancelable() {
            links.push(("Cancel visit".into(), Subject::CancelVisit));
        }
        return links;
    }
    if let Subject::VisitMembers(page) | Subject::AlvaVisitMembers(page) = subject {
        let alva = matches!(subject, Subject::AlvaVisitMembers(_));
        let site = if alva { Site::Alva } else { Site::Lind };
        let remote = s
            .independent_family(site)
            .is_some_and(|f| f.aftermath.is_none());
        if !s.expansion.visit_editable_at(remote, site) {
            return vec![(
                format!("Back to {}", if alva { "Alva" } else { "Lind" }),
                Subject::RemoteFarm(site.id()),
            )];
        }
        let menu = |page| {
            if alva {
                Subject::AlvaVisitMembers(page)
            } else {
                Subject::VisitMembers(page)
            }
        };
        let eligible: Vec<_> = s
            .expansion
            .residents()
            .filter(|&id| {
                s.expansion.resident_adult_slot(id).is_some()
                    && (!s.expansion.raid_requested() || s.expansion.has_equipment(id))
            })
            .collect();
        let pages = eligible.len().div_ceil(3).max(1);
        let page = page % pages;
        let picked = s.expansion.visit_members();
        let mut choices = eligible
            .into_iter()
            .skip(page * 3)
            .take(3)
            .filter_map(|id| {
                let p = s.people.get(id)?;
                let selected = picked.contains(&id);
                (selected || picked.len() < 4).then(|| {
                    (
                        format!("{} {}", if selected { "-" } else { "+" }, p.name),
                        Subject::ToggleVisit(id, page),
                    )
                })
            })
            .collect::<Vec<_>>();
        if pages > 1 {
            choices.push(("More".into(), menu((page + 1) % pages)));
        }
        if s.expansion.can_start_visit_at(remote, site) {
            choices.push((
                if s.expansion.raid_requested() {
                    "Confirm raid".into()
                } else if s.expansion.tax_requested() {
                    "Start tax visit".into()
                } else {
                    "Start visit".into()
                },
                if s.expansion.raid_requested() {
                    Subject::ConfirmRaid
                } else {
                    Subject::StartVisit
                },
            ));
        }
        choices.push((
            if alva {
                "Back to Alva".into()
            } else {
                "Back to Lind".into()
            },
            Subject::RemoteFarm(site.id()),
        ));
        return choices;
    }
    if let Subject::GiftDonors(page) | Subject::AlvaGiftDonors(page) = subject {
        let alva = matches!(subject, Subject::AlvaGiftDonors(_));
        let site = if alva { Site::Alva } else { Site::Lind };
        let eligible: Vec<_> = s
            .expansion
            .residents()
            .filter(|&id| s.expansion.can_order_gift_at(id, s, site))
            .collect();
        let pages = eligible.len().div_ceil(4).max(1);
        let page = page % pages;
        let mut choices = eligible
            .into_iter()
            .skip(page * 4)
            .take(4)
            .filter_map(|id| {
                s.people
                    .get(id)
                    .map(|p| (p.name.clone(), Subject::Resident(id)))
            })
            .collect::<Vec<_>>();
        if pages > 1 {
            choices.push((
                "More donors".into(),
                if alva {
                    Subject::AlvaGiftDonors((page + 1) % pages)
                } else {
                    Subject::GiftDonors((page + 1) % pages)
                },
            ));
        }
        choices.push((
            if alva {
                "Back to Alva".into()
            } else {
                "Back to Lind".into()
            },
            Subject::RemoteFarm(site.id()),
        ));
        return choices;
    }
    if let Subject::Resident(id) = subject {
        return resident_home(s, id, workers.iter().copied().find(|w| w.id == id))
            .and_then(|home| {
                let target = match home {
                    1 => Subject::Home,
                    2 => Subject::NewHome,
                    _ => Subject::Expansion(crate::expansion::slot_for(home)?),
                };
                Some((format!("Back to farmstead {home}"), target))
            })
            .into_iter()
            .collect();
    }
    let ids: Vec<_> = match subject {
        Subject::Home => workers
            .iter()
            .filter(|w| w.home_id == 1)
            .map(|w| w.id)
            .chain(s.chore_residents())
            .collect(),
        Subject::NewHome => workers
            .iter()
            .filter(|w| w.home_id == 2)
            .map(|w| w.id)
            .chain(s.home_two_family_ids())
            .collect(),
        Subject::Expansion(slot)
            if s.expansion
                .families
                .get(slot)
                .is_some_and(|f| !f.phase.visiting()) =>
        {
            s.expansion.member_ids(slot).to_vec()
        }
        _ => vec![],
    };
    ids.into_iter()
        .filter_map(|id| {
            s.people
                .get(id)
                .map(|p| (p.name.clone(), Subject::Resident(id)))
        })
        .collect()
}

fn refresh_household_links(
    state: Res<Inspection>,
    s: Res<Settlement>,
    workers: Query<&Worker>,
    rig: Res<CameraRig>,
    mut row: Query<&mut Node, (With<HouseholdLinkRow>, Without<HouseholdLink>)>,
    mut links: Query<(&HouseholdLink, &Children, &mut InspectButton, &mut Node)>,
    mut labels: Query<&mut Text>,
) {
    let choices = state
        .subject
        .filter(|_| rig.mode == CameraMode::Strategy || !rig.captured)
        .map_or_else(Vec::new, |subject| {
            household_links(subject, &s, &workers.iter().collect::<Vec<_>>())
        });
    for mut node in &mut row {
        let resident = matches!(state.subject, Some(Subject::Resident(_)));
        node.position_type = if resident {
            PositionType::Absolute
        } else {
            PositionType::Relative
        };
        node.right = if resident { px(12) } else { Val::Auto };
        node.top = if resident { px(12) } else { Val::Auto };
        node.bottom = Val::Auto;
        node.display = if choices.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
    }
    for (link, children, mut target, mut node) in &mut links {
        if let Some((name, subject)) = choices.get(link.0) {
            target.0 = Some(*subject);
            node.display = Display::Flex;
            if let Some(&label) = children.first()
                && let Ok(mut text) = labels.get_mut(label)
            {
                if text.0 != *name {
                    text.0.clone_from(name);
                }
            }
        } else {
            target.0 = None;
            node.display = Display::None;
        }
    }
}

fn sync_buttons(
    state: Res<Inspection>,
    s: Res<Settlement>,
    workers: Query<&Worker>,
    mut buttons: Query<(&InspectButton, &Hovered, &mut BackgroundColor)>,
) {
    for (button, hovered, mut color) in &mut buttons {
        let absent = match button.0 {
            Some(Subject::Resident(id)) => !resident_present(id, &s, &workers),
            Some(Subject::Expansion(slot)) => s
                .expansion
                .families
                .get(slot)
                .is_none_or(|f| f.phase.visiting()),
            _ => false,
        };
        color.0 = if absent {
            Color::srgb(0.13, 0.16, 0.15)
        } else if button.0 == state.subject {
            Color::srgb(0.43, 0.35, 0.16)
        } else if hovered.get() {
            Color::srgb(0.32, 0.37, 0.29)
        } else {
            Color::srgb(0.25, 0.28, 0.23)
        };
    }
}

#[cfg(test)]
pub(crate) fn activate_household_link(app: &mut App, target: Subject) -> bool {
    app.world_mut().resource_mut::<CameraRig>().captured = false;
    app.update();
    let button = app
        .world_mut()
        .query_filtered::<(Entity, &InspectButton, &Node), With<HouseholdLink>>()
        .iter(app.world())
        .find(|(_, b, n)| b.0 == Some(target) && n.display == Display::Flex)
        .map(|(e, _, _)| e);
    if let Some(entity) = button {
        app.world_mut().trigger(Activate { entity });
        app.update();
        true
    } else {
        false
    }
}
// Drive the actual resident menu in ECS integration tests, including its
// visible-button gate and the same Activate event as a mouse click.
#[cfg(test)]
pub(crate) fn activate_resident_chore(app: &mut App, id: u32, label: &str) -> bool {
    app.world_mut().resource_mut::<CameraRig>().captured = false;
    app.world_mut().resource_mut::<Inspection>().subject = Some(Subject::Resident(id));
    app.update();
    let button = app
        .world_mut()
        .query::<(Entity, &ResidentAction, &Node)>()
        .iter(app.world())
        .find(|(_, action, node)| action.label() == label && node.display == Display::Flex)
        .map(|(entity, _, _)| entity);
    if let Some(entity) = button {
        app.world_mut().trigger(Activate { entity });
        app.update();
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn specialist_buttons_do_not_issue_orders_for_the_wrong_resident() {
        use crate::{dairy::MILKER, hunting::HUNTER, poultry::CHILD};
        use ResidentAction as A;
        let mut s = Settlement::playable();
        let mut ui = OrderState::default();
        assert_eq!(
            A::ALL
                .into_iter()
                .filter(|a| a.allowed(MILKER, &s, None))
                .map(A::label)
                .collect::<Vec<_>>(),
            ["Milk a cow", "Fetch water"]
        );
        assert_eq!(
            A::ALL
                .into_iter()
                .filter(|a| a.allowed(HUNTER, &s, None))
                .map(A::label)
                .collect::<Vec<_>>(),
            ["Go hunting"]
        );
        A::MilkCow.order(CHILD, &mut s, None, &mut ui);
        A::Hunt.order(MILKER, &mut s, None, &mut ui);
        assert!(!s.dairy.as_ref().unwrap().trip_queued());
        assert!(!s.hunt.as_ref().unwrap().trip_queued());
        A::MilkCow.order(MILKER, &mut s, None, &mut ui);
        A::Hunt.order(HUNTER, &mut s, None, &mut ui);
        assert!(resident_card(MILKER, &s, &[]).contains("Queued: milk a ready cow"));
        assert!(resident_card(HUNTER, &s, &[]).contains("Queued: one hunting outing"));
    }

    #[test]
    fn resident_actions_use_real_roles_and_children_cannot_issue_adult_orders() {
        use ResidentAction as A;
        let mut s = Settlement::playable();
        let founder = Worker::default();
        let mut ui = OrderState::default();
        assert_eq!(
            A::ALL
                .into_iter()
                .filter(|a| a.allowed(crate::poultry::CHILD, &s, None))
                .map(A::label)
                .collect::<Vec<_>>(),
            ["Collect egg", "Feed hens"]
        );
        A::Woodland.order(crate::poultry::CHILD, &mut s, None, &mut ui);
        assert_eq!(ui.feedback, OrderState::default().feedback);
        A::Woodland.order(1, &mut s, Some(&founder), &mut ui);
        assert!(ui.feedback.contains("fell and haul"));
        A::Fish.order(1, &mut s, Some(&founder), &mut ui);
        assert!(s.fishery.fishing_ordered);
        assert!(s.request_helper());
        assert!(!A::Fish.allowed(1, &s, Some(&founder)));
        assert!(!A::CollectEgg.allowed(1, &s, Some(&founder)));
        let card = resident_card(crate::poultry::CHILD, &s, &[&founder]);
        assert!(
            card.contains("Hjorulf")
                && card.contains("Age: 8")
                && card.contains("Parent: Hegbjarn")
        );
        assert!(card.contains("Wellbeing: pantry empty"));
    }

    #[test]
    fn helper_has_real_land_chore_buttons_in_both_views() {
        use ResidentAction as A;
        let mut game = app();
        let mut helper = Worker::default();
        helper.id = 2;
        helper.role = crate::simulation::WorkerRole::Coastal;
        game.world_mut().spawn(helper);
        {
            let mut s = game.world_mut().resource_mut::<Settlement>();
            s.request_helper();
            s.coastal_assigned = true;
            s.people.register(2);
        }
        for mode in [CameraMode::Strategy, CameraMode::FirstPerson] {
            {
                let mut rig = game.world_mut().resource_mut::<CameraRig>();
                rig.mode = mode;
                rig.captured = false;
            }
            game.world_mut().resource_mut::<Inspection>().subject = Some(Subject::Resident(2));
            game.update();
            let visible = game
                .world_mut()
                .query::<(&ResidentAction, &Node)>()
                .iter(game.world())
                .filter(|(_, n)| n.display == Display::Flex)
                .map(|(a, _)| *a)
                .collect::<Vec<_>>();
            for a in [
                A::Woodland,
                A::Sow,
                A::Reap,
                A::Shear,
                A::BringFood,
                A::BringFuel,
                A::Fish,
                A::SaltFish,
            ] {
                assert!(visible.contains(&a));
            }
            assert!(!visible.contains(&A::CollectEgg));
            for (action, duty) in [
                (A::Woodland, HelperDuty::Woodland),
                (A::Shear, HelperDuty::Sheep),
                (A::BringFood, HelperDuty::Food),
                (A::BringFuel, HelperDuty::Fuel),
                (A::Sow, HelperDuty::Field),
                (A::Fish, HelperDuty::Coastal),
            ] {
                let button = game
                    .world_mut()
                    .query::<(Entity, &ResidentAction)>()
                    .iter(game.world())
                    .find(|(_, a)| **a == action)
                    .unwrap()
                    .0;
                game.world_mut().trigger(Activate { entity: button });
                game.update();
                let s = game.world().resource::<Settlement>();
                assert_eq!(s.helper_duty, duty);
            }
        }
        assert!(
            game.world()
                .resource::<Settlement>()
                .fishery
                .fresh
                .as_ref()
                .unwrap()
                .ordered
        );
    }

    #[test]
    fn same_well_can_be_selected_from_overhead_and_ground() {
        let s = Settlement::default();
        let p = crate::expansion::water::CENTER;
        assert_eq!(
            pick_subject(
                Vec3::new(p.x, 30., p.y),
                Vec3::NEG_Y,
                &s,
                std::iter::empty()
            ),
            Some(Subject::Well)
        );
        let ground = crate::expansion::water::DRAW;
        assert_eq!(
            pick_subject(
                Vec3::new(ground.x, crate::landscape::height(ground) + 1.2, ground.y),
                Vec3::X,
                &s,
                std::iter::empty()
            ),
            Some(Subject::Well)
        );
        assert!(description(Subject::Well, &s, &[]).contains("0 buckets drawn"));
    }
    #[test]
    fn same_remote_site_is_picked_from_overhead_and_ground() {
        let s = Settlement::default();
        let p = crate::remote_farm::CENTER;
        let site = Subject::RemoteFarm(crate::remote_farm::ID);
        assert_eq!(
            pick_subject(
                Vec3::new(p.x, 30., p.y),
                Vec3::NEG_Y,
                &s,
                std::iter::empty()
            ),
            Some(site)
        );
        let approach = crate::remote_farm::APPROACH;
        assert_eq!(
            pick_subject(
                Vec3::new(
                    approach.x,
                    crate::landscape::height(approach) + 1.65,
                    approach.y
                ),
                Vec3::NEG_Z,
                &s,
                std::iter::empty()
            ),
            Some(site)
        );
        assert!(description(site, &s, &[]).contains("Independent"));
        assert!(household_links(site, &s, &[]).is_empty());
    }
    #[test]
    fn independent_residents_are_clickable_but_have_no_player_chores() {
        use crate::remote_farm::family::{Family, GROWER, MEMBERS};
        let s = Settlement {
            remote_family: Some(Family::new(1)),
            ..Settlement::default()
        };
        let farm = Subject::RemoteFarm(crate::remote_farm::ID);
        let f = s.remote_family.as_ref().unwrap();
        let links = household_links(farm, &s, &[]);
        assert_eq!(links.len(), 3);
        for id in MEMBERS {
            let pose = f.pose(id).unwrap();
            let p = pose.position;
            let target = Subject::RemoteResident(id);
            assert_eq!(
                pick_subject(
                    Vec3::new(p.x, 30., p.y),
                    Vec3::NEG_Y,
                    &s,
                    std::iter::empty()
                ),
                Some(target)
            );
            assert!(description(target, &s, &[]).contains("No player orders"));
            assert_eq!(
                household_links(target, &s, &[]),
                vec![("Back to Lind farm".into(), farm)]
            );
            assert!(!ResidentAction::Woodland.allowed(id, &s, None));
        }
        let p = f.pose(GROWER).unwrap().position;
        assert_eq!(
            pick_subject(
                Vec3::new(p.x, crate::landscape::height(p) + 0.8, p.y + 1.5),
                Vec3::NEG_Z,
                &s,
                std::iter::empty()
            ),
            Some(Subject::RemoteResident(GROWER))
        );
    }

    #[test]
    fn alva_house_and_named_people_are_selectable_without_lind_orders() {
        use crate::remote_farm::{
            SECOND_APPROACH, SECOND_CENTER, Site,
            family::{Family, SECOND_GROWER},
        };
        let mut s = Settlement::default();
        s.remote_family = Some(Family::new(1));
        s.second_remote_family = Some(Family::new_at(Site::Alva, 1));
        let site = Subject::RemoteFarm(Site::Alva.id());
        let p = SECOND_CENTER;
        assert_eq!(
            pick_subject(
                Vec3::new(p.x, 30., p.y),
                Vec3::NEG_Y,
                &s,
                std::iter::empty()
            ),
            Some(site)
        );
        let p = SECOND_APPROACH;
        assert_eq!(
            pick_subject(
                Vec3::new(p.x, crate::landscape::height(p) + 1.4, p.y),
                Vec3::NEG_Z,
                &s,
                std::iter::empty()
            ),
            Some(site)
        );
        assert!(description(site, &s, &[]).contains("Arvid, Ragna and Disa"));
        assert_eq!(household_links(site, &s, &[]).len(), 3);
        for id in Site::Alva.members() {
            let target = Subject::RemoteResident(id);
            let p = s
                .independent_resident(id)
                .unwrap()
                .pose(id)
                .unwrap()
                .position;
            assert_eq!(
                pick_subject(
                    Vec3::new(p.x, 30., p.y),
                    Vec3::NEG_Y,
                    &s,
                    std::iter::empty()
                ),
                Some(target)
            );
            assert!(description(target, &s, &[]).contains("Alva farm"));
            assert!(description(target, &s, &[]).contains("No player orders"));
            assert_eq!(
                household_links(target, &s, &[]),
                vec![("Back to Alva farm".into(), site)]
            );
            assert!(!ResidentAction::Woodland.allowed(id, &s, None));
        }
        let p = s
            .independent_resident(SECOND_GROWER)
            .unwrap()
            .pose(SECOND_GROWER)
            .unwrap()
            .position;
        assert_eq!(
            pick_subject(
                Vec3::new(p.x, crate::landscape::height(p) + 0.8, p.y + 1.5),
                Vec3::NEG_Z,
                &s,
                std::iter::empty()
            ),
            Some(Subject::RemoteResident(SECOND_GROWER))
        );
    }

    #[test]
    fn ruined_lind_can_be_inspected_without_a_ghost_resident() {
        use crate::remote_farm::family::{CHILD, Family, GROWER, PARTNER};
        let mut f = Family::new(1);
        let before = f.pose(GROWER).unwrap().position;
        assert!(f.ruin(crate::calendar::Calendar::default().date()));
        let s = Settlement {
            remote_family: Some(f),
            ..default()
        };
        let farm = Subject::RemoteFarm(crate::remote_farm::ID);
        let f = s.remote_family.as_ref().unwrap();
        assert_ne!(
            pick_subject(
                Vec3::new(before.x, 30., before.y),
                Vec3::NEG_Y,
                &s,
                std::iter::empty()
            ),
            Some(Subject::RemoteResident(GROWER))
        );
        let p = crate::remote_farm::CENTER;
        assert_eq!(
            pick_subject(
                Vec3::new(p.x, 30., p.y),
                Vec3::NEG_Y,
                &s,
                std::iter::empty()
            ),
            Some(farm)
        );
        let p = crate::remote_farm::APPROACH;
        assert_eq!(
            pick_subject(
                Vec3::new(p.x, crate::landscape::height(p) + 1.2, p.y),
                Vec3::NEG_Z,
                &s,
                std::iter::empty()
            ),
            Some(farm)
        );
        for id in [PARTNER, CHILD] {
            let at = f.pose(id).unwrap().position;
            assert_eq!(
                pick_subject(
                    Vec3::new(at.x, 30., at.y),
                    Vec3::NEG_Y,
                    &s,
                    std::iter::empty()
                ),
                Some(Subject::RemoteResident(id))
            );
        }
        assert!(description(Subject::RemoteResident(GROWER), &s, &[]).contains("Died at age"));
        assert!(description(farm, &s, &[]).contains("HOME LOST"));
        assert_eq!(household_links(farm, &s, &[]).len(), 3);
    }

    #[test]
    fn picks_nearest_live_subject_without_selecting_through_house_or_tree() {
        let mut s = Settlement::default();
        let mut worker = Worker::default();
        let down = Vec3::NEG_Y;
        assert_eq!(
            pick_subject(
                Vec3::new(worker.position.x, 10., worker.position.y),
                down,
                &s,
                std::iter::once(&worker)
            ),
            Some(Subject::Resident(1))
        );
        assert_eq!(
            pick_subject(Vec3::new(2., 10., 0.), down, &s, std::iter::once(&worker)),
            Some(Subject::Home)
        );
        worker.position = Vec2::new(2., -4.);
        assert_eq!(
            pick_subject(
                Vec3::new(2., 1., 10.),
                Vec3::NEG_Z,
                &s,
                std::iter::once(&worker)
            ),
            Some(Subject::Home)
        );
        worker.position = Vec2::new(2., 4.);
        assert_eq!(
            pick_subject(
                Vec3::new(2., 1., 10.),
                Vec3::NEG_Z,
                &s,
                std::iter::once(&worker)
            ),
            Some(Subject::Resident(1))
        );
        worker.position = crate::simulation::TREE_POSITIONS[0];
        assert_eq!(
            pick_subject(
                Vec3::new(worker.position.x, 10., worker.position.y),
                down,
                &s,
                std::iter::once(&worker)
            ),
            None
        );
        let berth = crate::shipping::BERTH;
        let origin = Vec3::new(berth.x, 10., berth.y);
        assert_eq!(pick_subject(origin, down, &s, std::iter::empty()), None);
        s.voyage.phase = crate::shipping::VoyagePhase::Loading;
        assert_eq!(
            pick_subject(origin, down, &s, std::iter::empty()),
            Some(Subject::Boat)
        );
        s.voyage.phase = crate::shipping::VoyagePhase::Completed;
        assert_eq!(pick_subject(origin, down, &s, std::iter::empty()), None);
        assert_eq!(
            pick_subject(Vec3::splat(40.), down, &s, std::iter::empty()),
            None
        );
    }
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CameraRig>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_plugins((
                crate::simulation::SimulationPlugin,
                crate::orders::OrdersPlugin,
                InspectionPlugin,
            ));
        app.world_mut()
            .resource_mut::<crate::session::Session>()
            .paused = true;
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app
    }
    fn key(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }
    fn activate(app: &mut App, subject: Option<Subject>) {
        let button = app
            .world_mut()
            .query::<(Entity, &InspectButton)>()
            .iter(app.world())
            .find(|(_, button)| button.0 == subject)
            .unwrap()
            .0;
        app.world_mut().trigger(Activate { entity: button });
        app.update();
    }
    #[test]
    fn household_names_open_the_same_resident_bar_and_back_link_in_both_views() {
        let mut app = app();
        app.world_mut().insert_resource(Settlement::playable());
        let before = serde_json::to_string(app.world().resource::<Settlement>()).unwrap();
        for mode in [CameraMode::Strategy, CameraMode::FirstPerson] {
            app.world_mut().resource_mut::<CameraRig>().mode = mode;
            app.world_mut().resource_mut::<Inspection>().subject = Some(Subject::Home);
            app.update();
            let child = Some(Subject::Resident(crate::poultry::CHILD));
            let link = app
                .world_mut()
                .query_filtered::<(Entity, &InspectButton), With<HouseholdLink>>()
                .iter(app.world())
                .find(|(_, button)| button.0 == child)
                .unwrap()
                .0;
            app.world_mut().trigger(Activate { entity: link });
            app.update();
            assert_eq!(app.world().resource::<Inspection>().subject, child);
            let back = app
                .world_mut()
                .query_filtered::<(Entity, &InspectButton), With<HouseholdLink>>()
                .iter(app.world())
                .find(|(_, button)| button.0 == Some(Subject::Home))
                .unwrap()
                .0;
            app.world_mut().trigger(Activate { entity: back });
            app.update();
            assert_eq!(
                app.world().resource::<Inspection>().subject,
                Some(Subject::Home)
            );
            // An unestablished outlying farmstead cannot steal selection.
            activate(&mut app, Some(Subject::Expansion(2)));
            assert_eq!(
                app.world().resource::<Inspection>().subject,
                Some(Subject::Home)
            );
        }
        assert_eq!(
            serde_json::to_string(app.world().resource::<Settlement>()).unwrap(),
            before
        );
    }

    #[test]
    fn focused_ui_cycles_without_mutating_world_and_cannot_leak_clicks_or_buttons() {
        let mut app = app();
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(app.world())
            .unwrap();
        let before = serde_json::to_vec(app.world().resource::<Settlement>()).unwrap();
        for mode in [CameraMode::Strategy, CameraMode::FirstPerson] {
            app.world_mut().resource_mut::<CameraRig>().mode = mode;
            app.world_mut().resource_mut::<CameraRig>().captured = false;
            app.world_mut().resource_mut::<Inspection>().subject = Some(Subject::Home);
            key(&mut app, KeyCode::KeyI);
            assert_eq!(
                app.world().resource::<Inspection>().subject,
                Some(Subject::Resident(1))
            );
            key(&mut app, KeyCode::KeyI);
            assert_eq!(
                app.world().resource::<Inspection>().subject,
                Some(Subject::Boat)
            );
            key(&mut app, KeyCode::KeyI);
            assert_eq!(app.world().resource::<Inspection>().subject, None);
            key(&mut app, KeyCode::KeyI);
            assert_eq!(
                app.world().resource::<Inspection>().subject,
                Some(Subject::Home)
            );
            key(&mut app, KeyCode::F2);
            assert!(app.world().resource::<Inspection>().details);
            key(&mut app, KeyCode::F2);
            assert!(!app.world().resource::<Inspection>().details);
        }
        app.world_mut().resource_mut::<CameraRig>().mode = CameraMode::Strategy;
        activate(&mut app, Some(Subject::Boat));
        assert_eq!(
            app.world().resource::<Inspection>().subject,
            Some(Subject::Boat)
        );
        activate(&mut app, Some(Subject::Resident(2)));
        assert_eq!(
            app.world().resource::<Inspection>().subject,
            Some(Subject::Boat)
        );
        activate(&mut app, None);
        assert_eq!(app.world().resource::<Inspection>().subject, None);
        assert!(app.world().resource::<Inspection>().claimed_click);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        key(&mut app, KeyCode::KeyI);
        key(&mut app, KeyCode::F2);
        activate(&mut app, Some(Subject::Home));
        assert_eq!(app.world().resource::<Inspection>().subject, None);
        assert!(!app.world().resource::<Inspection>().details);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.update();
        assert_eq!(app.world().resource::<Inspection>().subject, None);
        activate(&mut app, Some(Subject::Home));
        let mut helper = Worker::default();
        helper.id = 2;
        helper.role = crate::simulation::WorkerRole::Coastal;
        let helper = app.world_mut().spawn(helper).id();
        key(&mut app, KeyCode::KeyI);
        key(&mut app, KeyCode::KeyI);
        assert_eq!(
            app.world().resource::<Inspection>().subject,
            Some(Subject::Resident(2))
        );
        app.world_mut().despawn(helper);
        app.update();
        assert_eq!(
            app.world().resource::<Inspection>().subject,
            Some(Subject::Home)
        );
        assert_eq!(
            serde_json::to_vec(app.world().resource::<Settlement>()).unwrap(),
            before
        );
        assert_eq!(
            app.world()
                .resource::<crate::simulation::SimulationClock>()
                .0,
            0.0
        );
        let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
        w.set_cursor_position(Some(Vec2::new(1200., 100.)));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert!(app.world().resource::<Inspection>().claimed_click);
    }
    #[test]
    fn both_views_can_reach_resident_three_without_resident_two() {
        let mut app = app();
        let mut neighbor = Worker::for_home(2);
        neighbor.id = 3;
        app.world_mut().spawn(neighbor);
        app.world_mut()
            .resource_mut::<Settlement>()
            .people
            .register(3);
        for mode in [CameraMode::Strategy, CameraMode::FirstPerson] {
            app.world_mut().resource_mut::<CameraRig>().mode = mode;
            app.world_mut().resource_mut::<Inspection>().subject = Some(Subject::Home);
            for subject in [Subject::Resident(1), Subject::Resident(3), Subject::Boat] {
                key(&mut app, KeyCode::KeyI);
                assert_eq!(app.world().resource::<Inspection>().subject, Some(subject));
            }
        }
        let world = app.world_mut();
        let mut query = world.query::<&Worker>();
        let text = description(
            Subject::Resident(3),
            world.resource::<Settlement>(),
            &query.iter(world).collect::<Vec<_>>(),
        );
        assert!(text.contains("Rodvisl (#3)"));
        assert!(text.contains("Age: 31 | Household: 2"));
        assert!(text.contains("Sibling: Hegbjarn"));
    }
    #[test]
    fn known_family_links_are_reciprocal_and_identical_in_both_inspectors() {
        let mut app = app();
        let mut s = Settlement::playable();
        s.people.register(3);
        s.people.register_home_two(s.calendar.year);
        s.people.register_expansion(0, false, s.calendar.year);
        s.homestead.family = Some(Default::default());
        let reload: Settlement = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(reload.people, s.people);
        assert!(resident_header(&reload, 9, "Visiting family").contains("Child: Tove"));
        assert!(resident_header(&reload, 10, "Visiting family").contains("Child: Tove"));
        assert!(resident_header(&reload, 11, "Visiting family").contains("Parents: Asgaut, Inga"));
        // Unspawned expansion residents should not appear among the active,
        // selectable subjects of this UI fixture.
        s = Settlement::playable();
        s.people.register(3);
        s.people.register_home_two(s.calendar.year);
        s.homestead.family = Some(Default::default());
        app.world_mut().insert_resource(s);
        let mut neighbor = Worker::for_home(2);
        neighbor.id = 3;
        app.world_mut().spawn(neighbor);
        let expected = [
            (1, "Sibling: Rodvisl", "Child: Hjorulf"),
            (3, "Spouse: Ragnhild", "Children: Orm, Liv"),
            (4, "Parent: Hegbjarn", "Role: household child"),
            (6, "Spouse: Rodvisl", "Children: Orm, Liv"),
            (7, "Parents: Rodvisl, Ragnhild", "Sibling: Liv"),
            (8, "Parents: Rodvisl, Ragnhild", "Sibling: Orm"),
        ];
        let before = serde_json::to_vec(app.world().resource::<Settlement>()).unwrap();
        let mut strategy = Vec::new();
        for mode in [CameraMode::Strategy, CameraMode::FirstPerson] {
            app.world_mut().resource_mut::<CameraRig>().mode = mode;
            for (i, (id, first, second)) in expected.into_iter().enumerate() {
                app.world_mut().resource_mut::<Inspection>().subject = Some(Subject::Resident(id));
                app.update();
                let world = app.world_mut();
                let text = world
                    .query_filtered::<&Text, With<InspectorText>>()
                    .single(world)
                    .unwrap();
                assert!(text.contains(first) && text.contains(second), "{text:?}");
                if id == 4 {
                    assert!(!text.contains("Eilikn"));
                    assert!(!text.contains("Parents:"));
                }
                if mode == CameraMode::Strategy {
                    strategy.push(text.0.clone());
                } else {
                    assert_eq!(text.0, strategy[i]);
                }
            }
        }
        assert_eq!(
            serde_json::to_vec(app.world().resource::<Settlement>()).unwrap(),
            before
        );
    }

    #[test]
    fn descriptions_follow_actual_owned_food_and_the_current_cargo_slot() {
        let mut s = Settlement::default();
        let mut worker = Worker::default();
        worker.carrying_fish = Some(2);
        worker.task = Task::Coastal(C::ToFishHome);
        s.fishery.fish[2] = FishLocation::CarriedPreserved;
        let text = description(Subject::Resident(1), &s, &[&worker]);
        assert!(text.contains("Carrying salted fish home") && text.contains("salted fish #3"));
        s.farm.grain[0] = GrainLocation::Home(1);
        s.farm.grain[1] = GrainLocation::Home(99);
        s.fishery.fish[0] = FishLocation::Home(1);
        s.logs[0] = LogLocation::Home(1);
        let home = description(Subject::Home, &s, &[&worker]);
        assert!(
            home.contains("Pantry: 1 grain / 1 salted fish")
                && home.contains("Owned firewood: 1 / 3")
        );
        s.flock.wool = [
            WoolLocation::Trader,
            WoolLocation::Carried,
            WoolLocation::Aboard,
            WoolLocation::Exported,
        ];
        let text = description(Subject::Boat, &s, &[&worker]);
        for phrase in [
            "Wool #1: paid at shore booth",
            "Wool #2: resident carrying",
            "Wool #3: aboard",
            "Wool #4: exported",
        ] {
            assert!(text.contains(phrase));
        }
    }
}
