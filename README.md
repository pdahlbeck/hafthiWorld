# hafthiWorld

Rust + Bevy 0.20 settlement simulation inspired by Viking Age Gotland. The second scoped milestone from [issue #1](https://github.com/pdahlbeck/hafthiWorld/issues/1) adds a playable resource chain: **order tree felling → carry logs to storage → carry stored timber to a construction site → finish a timber rack**. Strategy and first person observe the same running ECS world. Milestone 3 adds an original procedural coastal visual pass and portable performance instrumentation. The following small slices add a crop/seed loop, a two-sheep fleece chain and a first owned household pantry and a finite shore barter offer, using the same worker and storage. The founder, optional coastal helper, three individually managed plots, working woodland and material-backed timber rack remain the same shared simulation in both views. A fresh session is solo; **N** invites the second resident and assigns coastal work, as described below. Earlier smoke tests assume N is omitted.

## Household routine

In a fresh game, the founder sows when the season allows, reaps ripe crops,
saves one sack for seed, and carries stored food to an empty pantry. The
second farmstead also fetches real food once its resident has arrived. These
are normal worker jobs, not passive production. Already ordered construction,
forestry, and trading still use their existing routes and priorities.

**F8** toggles the routine in either camera view. Switching it off does not
cancel work already under way or clear manually placed orders. The setting is
saved; saves from before the routine was added start in manual mode to
preserve their planned work. Fishing, shearing and other production still
require their existing orders in this slice.

## Hens and eggs

Start a fresh game and look beside the longhouse, on the field side. Two
hens walk between feeding patches, peck and settle in individual straw
nests. When an egg is actually laid, **Hjorulf** goes there on his own,
picks up that same egg and carries it in a basket to the pantry. The four
pantry slots fill only from real deliveries; the household can eat the eggs
after grain and preserved fish. Eggs don't add an adult worker or replace
the regular grain and fish supply jobs.

**I** cycles to Hjorulf in either view (**R4** or click him in strategy).
**Space** pauses hen and child movement and the pantry clock together.
**F5/F9** preserves the flock, egg slots and the child's current chore. Older
saves load without changing existing people or stock. Turn the household
routine on with **F8** to introduce the poultry and child to an older save
(if the routine is already on, turn it off and back on). Switching it off
stops new collection trips, but a trip already under way finishes.

[Faunal material from Fröjel/Ridanäs](https://www.gotland-fieldschool.com/GwenBakke.pdf#page=39)
includes chicken remains. [Tjängvide G 110](https://gotlandicpicturestones.se/s/index/item/2052)
inspired the fictional child's name. His kinship, the division of chores,
hen colors, nest construction and compressed cycle are game choices rather
than archaeological reconstructions.

## Woodland outings and food

Sven is a named member of the first household. In a new game he can head out
while the household routine is active, outside winter, and while there is room
for a game bundle. Sometimes he returns empty-handed. On a successful outing
he carries one actual bundle home and sets it on a dedicated shelf. The
household eats that bundle using the same ration clock as its other food;
none is added merely by leaving the village.

Select **Hunt** in the strategy inspector, click Sven, or cycle residents
with **I** in either view. Previous saves retain their old residents and
cargo on load. Switch the routine on with **F8** (off and then on if already
active) to welcome Sven in an older save. Switching it off while out does not
cancel his delivery. The outing uses an abstract game outcome; it does not
simulate historical methods or assume a particular quarry, tool or catch rate.

## Grazing cows and milk

Two cows walk between patches beyond the sheep enclosure, stand and crop the
grass, then turn and walk to another patch. The selected cow holds still while
Eilikn approaches and milks it. When a cow is ready
and the shelf has room, **Eilikn** walks out of the longhouse doorway,
approaches the cow with an empty wooden vessel, and milks it. The same
filled bucket is carried back and left at the pantry. Milk is usable food
from that shelf only; it is used after grain and preserved fish and before
eggs. Each cow has its own recovery timer. The shelf holds two deliveries;
breeding, calves, spoilage and dairy processing are out of scope here.

**I** cycles to Eilikn in either view (**R5** or click her in strategy).
Cows, routes, bucket contents and both household chores pause and save
with the same world. **F8** stops future routine trips without interrupting
the milk delivery currently underway. A pre-dairy save remains unchanged on
load. Turn the routine on (or off and then on if already enabled) to add
the herd and dairy resident without resetting the earlier household.

[Fröjel/Ridanäs cattle age profiles](https://www.gotland-fieldschool.com/GwenBakke.pdf#page=66)
allow a cautious interpretation of dairying, not an identification of the
people who milked or a yield estimate. The fictional resident uses a name
inspired by Eilíkn in the later [Ardre inscription G 114](https://www.gotlandicpicturestones.se/s/index/item/2064).
Her role, the route, timing and animal appearance are game choices rather
than claims about a universal division of work.

## Standing woodland work

Press **Z** once to send the founder to the nearest reachable mature woodland
trees. The founder fells a visible tree, then hauls its two actual logs home
one at a time. The order continues without further input. It stops when the
18-log stockpile cannot accept another full tree; uncollected, carried and
already committed logs count toward that capacity. The separate cap on live
timber identities still applies. Press **Z** again to stop; felled timber is
still brought in. The timber inspector reports why an order stopped.

Felled trees leave low stumps you can step over in first person. They regrow
over two growing seasons (winter pauses growth). A single order works outwards
instead of cutting recently regrown trees again. The three planted plots
still use **1–3**, **F** and **X**. Building and winter reserves still follow
**M** priority. The two camera views share tree, stock, route and work state;
**F5/F9** preserves an underway trip and pauses upon loading. Old saves start
with the woodland order off and keep their original plots and logs.

## Named residents

Press **I** in either view to cycle through the living residents who have arrived.
In strategy, use the resident buttons (**R1**, **R2**, **R3**) or click a resident.
The panel displays a persistent ID, name, age, household, known sibling in the
settlement, job and carried item. If the second farmstead’s resident arrives
before the coastal worker, I still reaches that resident. Household membership
is not itself a family relationship.

Ages increase when the simulation calendar enters a new year, not when the
sunlight or camera changes. Loading a version-one save from before person
records were added assigns the same authored identities to the residents who
were already present, without replacing their jobs, cargo or household ties.
Their names, inspired by [Pilgårds G 280, Boge, dated 950–1000](https://runor.raa.se/inscription?id=7354fa45-142e-48f8-a87d-a4fba19932ac),
are used for fictional residents, not reconstructions of the people on the stone.
In both views, the inspector shows known spouses, siblings, parents and
children from the same resident records. Unknown relatives are not guessed.
The same timber entity turns with its carrier, resting lengthwise over a shoulder. The forward hand steadies it while the other can swing.

The second farmstead has one scripted first birth on the next new year
after the family settles (or the next future new year when an older save
resumes). The child has a stable identity, is carried initially and joins the
yard on his own short route at age two. At age five he plays over a wider
stretch of the yard. The same saved yard clock drives both routes, and both
cameras show the same child and current activity. This is prototype pacing, not
a historical demographic claim. The fictional name Fridbjorn draws on the
name form on the later [Valla runestone G 325](https://runor.raa.se/inscription?id=66da8926-44b0-47c5-8d7c-c825fdd6d8d6),
dated 1000–1099, not on evidence for this character. The child does not do adult work or change
ration quantities. Further births, deaths, inheritance and reputation are
not yet simulated. See [issue #12](https://github.com/pdahlbeck/hafthiWorld/issues/12).

## New farmsteads grow their own grain

With household routines on (**F8**), Asgaut, Hallvard and Botulf each work a separate
small field near their own farmstead. Each starts with one household-owned seed
batch rather than taking seed from the shared store. They sow in season, reap
and carry the sacks home. One sack from each harvest is reserved for that
farm's next sowing; the others feed its own family on the existing ration clock.
Shared surplus remains a fallback while there is no field work or local food.
Switching F8 off stops new work but never deletes a sack already in transit.
Existing saves keep any field and cargo they already have. A settled farm without
a field starts it on a suitable sowing day after play resumes with F8 enabled.
Yield, timings and field placement are prototype choices, not historical measurements.

## Resident deeds

The resident inspector (**I** in either view) shows the two latest dated deeds
and a total. A deed belongs to the worker who actually finishes assembling the
second farmstead, delivers traded salt to storage, or places an actual wool
bundle aboard the collection boat. Each loaded bundle earns one entry for the
resident who handled it, not for the visiting crew. A new farmstead builder
records one deed only when their family home is finished. Ordering a job, carrying
a pouch that has not arrived, and inviting someone to the finished farmstead
do not record deeds. The date comes from the game calendar, not real time.
Deeds survive saving and loading. Earlier saves without history start with no
recorded deeds, while in-progress work can record a deed when it finishes.
This first record of actual work is not a reputation or prestige score.

## Faster playtesting

Click **Test speed: 1x / 4x** above the pause/save panel, or press **F7**, to
switch test speed. Work, forest/crop growth, seasons, voyages and food/firewood
consumption all run four times faster. Camera movement, sunlight and the sea
stay at normal speed. Space pauses either speed. In first person, use F7 or
open and close the pause menu with Esc to release the mouse and click the button.

The setting starts at 1x on launch and is not written into save files. F9 retains
your current test-speed choice and loads the world paused, as before.

## Forestry and timber priorities

This version adds **two steps together**: replanting/regrowth and timber planning.
Select a felled plot with **1/2/3**, then press **X**. The founder must plant it;
the sapling takes two nonwinter growing seasons to mature. **F** then harvests
new timber without restoring old burned or installed wood. **M** cycles Balanced,
Building first and Winter reserves, and shows each plot's progress and timber needs.
See the [controls, allocation rules and limits](docs/forestry-and-timber.md).

## Second farmstead

Press **G** to order the marked farmstead west of the original house. It costs
**two stored timber units**, physically delivered by the founder, then 12 seconds
of assembly work. When it is complete, a family moves in without another order.
Rodvisl carries the actual food and
fuel; his spouse Ragnhild and their children Orm and Liv walk and rest
in their own yard. Use **I** in either view to see their names, ages and
relations. From the overhead view you can also click them. They are
persistent household members, not three additional logistics workers.
An older save with Rodvisl already there gains the missing family when
unpaused, with the old food, fuel, work and inventory left intact.
Together with the optional **N** coastal helper, the first two households have
six named residents (plus the separate poultry and dairy members in new games). **H2** in the inspector, or clicking the new
house, shows its own food and firewood. The new resident fetches real shared
supplies for household 2; H/K keep controlling the original household.

The initial six timber units are shared with the rack and winter fuel. If they
are spent, replant the stumps and harvest another crop before building. Nothing
refunds burned wood or duplicates goods for the new house.
See [second-household controls, validation and limits](docs/second-household.md).

## Families looking for a new farmstead

After farmstead 2 is occupied, other families occasionally walk up from the
shore path. When the HUD says a family wants to settle, press **G**. They need a
clear available plot and two unreserved timber units. The new family brings
the logs from shared storage themselves, puts up the walls and roof, then
settles into their yard. After farms 3 and 4 are occupied, Botulf, Astrid and Ulf
can arrive later and build farmstead 5. Five more families can then build
farms 6–10 on the eastern meadow, for ten households total. All eight expansion
plots use the same material-backed building, family, farming and supply rules;
this is not unrestricted free building. The plots and families are inspectable in strategy;
**I** cycles all current people in both views. The new houses, families and
in-flight timber are saved. With household routines on (**F8**), the new
families fetch one meal's worth of grain or salted fish and one bundle of fuel
at a time from the shared stores. They leave the last unreserved ration and
respect timber already needed for construction or existing fuel requests.
The same item is carried to the household's own outdoor racks, then eaten or
burned on its own ration or winter clock. Select a farm in the strategy view
to see its stocks, or use **I** to see who is carrying them. Turning F8 off
prevents new trips; a trip already underway finishes. Older saves keep the
existing families and supplies unchanged; their new routine can start once
the game is unpaused and F8 is on.

## Current resident review

The runtime people now use MIT-licensed Rocketbox head/hand anatomy and skin
maps with project-authored costume, an 80-joint skeleton and four native Bevy
animation clips. Each worker blends from its own saved task/clock; contact IK
corrects stance feet and reaches towards actual cargo. Space and F5/F9 preserve
paused and mid-transition poses; older saves load with default blend state.
The anatomical neck extends inside the collar and shares its upper-chest deformation.
**Tab** enters facing the founder in a fresh session; **F4** hides the HUD.
See [actual captures, provenance and remaining limits](docs/textured-residents.md).
All people still share one face; full skin SSS, new behavior AI, landscape
quality and the finished-game visual target remain unresolved.

## Current graphics review

High now uses Bevy's physical atmosphere, sky-driven environment illumination,
photographic exposure, ACES and contact shadows. Original textured reed roofing
and alpha-cut pine branches replace the flat roof and triangular needle fans;
terrain has broad material variation rather than a uniformly speckled surface.
Use `cargo run --release --locked -- --quality high`; **F4** hides the HUD.
Twilight keeps daylight exposure until the sun is below the horizon, with night
gain limited to five stops to prevent the reported sunset whiteout. **T** pauses
the sun and **Y** advances three hours for checking the cycle.
Low keeps the lighter lighting pipeline. See [renderer review](docs/physical-renderer.md)
for architecture, controls and remaining visual limitations. These changes do
not establish the supplied reference image's finished-game quality.

## Run

Install current stable Rust using [rustup](https://rustup.rs/) (edition 2024; tested here with Rust 1.99.1):

```sh
cargo run --release --locked
```

macOS uses Metal; Linux needs a working graphics driver/display and Bevy's native ALSA, udev, X11/Wayland and xkbcommon development libraries. No server, assets download or credentials are required to play. No macOS performance measurements were made in the Linux cloud environment.

## Controls

| Input | Strategy | First person |
| --- | --- | --- |
| Tab | Enter first person | Restore the previous strategy view |
| T / Y | Pause/resume sunlight / advance three hours | Same presentation controls |
| F2 | Toggle full settlement statistics | Same control, also with mouse released |
| I | Cycle inspection: home, present residents, boat, closed | Same control, also with mouse released |
| F3 | Hide/show performance panel | Same panel |
| Space | Pause/resume the settlement | Same control, also with mouse released |
| F7 / Test speed button | Toggle simulation between 1x and 4x | F7 works while captured; release mouse for the button |
| F5 / F9 | Save / load session | Same controls, also with mouse released |
| W/A/S/D | Orbit | Walk |
| Q/E or mouse wheel | Zoom | — |
| Arrow keys / Shift+arrows | Pan (automatically faster outside farmyards) / extra-fast pan | — |
| F10 | Show Lind farm / return (camera only) | Visit its observer viewpoint / return (camera only) |
| Hold right mouse + drag | Orbit | — |
| Mouse movement | — | Look while captured |
| Left Shift | — | Run |
| Left click | Select a tree crown/stump, or use the order buttons | Capture mouse after release/focus loss |
| 1 / 2 / 3 | Select tree | Select tree while mouse is captured |
| F | Order the selected plot felled | Same order while mouse is captured |
| Z | Start or stop the standing woodland order | Same order while mouse is captured |
| O / R | Order sowing / reap the ripe field | Same orders while mouse is captured |
| C | Order both sheep clipped | Same order while mouse is captured |
| H | Order stored grain or salted fish supplied to the home | Same order while mouse is captured |
| V | Order one stored sack per harvest saved as seed | Same order while mouse is captured |
| J | Order two stored wool per salt pouch at the shore visitor | Same order while mouse is captured |
| K | Order stored timber delivered as household firewood | Same order while mouse is captured |
| P | Order the four fish for salting and toggle recurring fresh household catches | Same order while mouse is captured |
| L | Order two raw fish salted with one real salt pouch | Same order while mouse is captured |
| N | Invite one coastal worker to the existing household | Same order while mouse is captured |
| G | Order second farmstead; once built, invite its resident | Same order while mouse is captured |
| X | Order replanting at the selected felled plot | Same order while mouse is captured |
| M | Cycle timber priority and open its inspector | Same order while mouse is captured |
| U | Request collection of the shore visitor's four paid wool bundles | Same order while mouse is captured |
| B | Order the fixed timber rack (two logs) | Same order while mouse is captured |
| Escape | Pause menu: Continue, Save game, Quit game... | Same menu, releases mouse; click the world to recapture |

The default HUD is compact. Press **F2** for the full counters used in the older smoke checks below. Clicking a resident, the house or a visible boat in strategy opens its inspector; tree selection and production keys retain their existing meaning.

The contiguous landscape now extends inland from the original -80 m boundary to -320 m, increasing the terrain footprint from 12,960 m² to 41,760 m². **F10** in strategy shows the independent Lind farm (about 220 m from the founder's home); press again to return to the exact previous strategy pose. Hold an arrow key to pan there normally: the observer accelerates smoothly from 5 m/s near the village to 40 m/s in the inland corridor, then slows near Lind farm for precise inspection. Shift+arrows still provide extra-fast pan (25–80 m/s). These camera speeds do not change resident travel or the first-person walking speed. Or walk the same land in first person. In first person F10 also visits a safe observer viewpoint by the farm and returns to the previous walking pose; this does not move any resident or affect the future journey duration. Click its thatched farmhouse to inspect its independent site ID and distance, or select Torsten, Sigrid and Yrsa directly (the farm card also links to each person). The family has a separate resident namespace and small barley field. Torsten fetches real seed, sows, reaps and physically carries each harvested sack into their own pantry; the first sack replenishes seed and the remainder is available for meals. Rations and repeated crops use the same calendar but remain independent of player F8 routines; actual voluntary gifts use a separate ledger. Sigrid and Yrsa spend time around their own yard. Older saves initialize this family only when simulation resumes; the paused save is unchanged. No player household slot is created and there are no player chore buttons for independent residents. After eight occupied homes, click Lind farm → **Donate food** → choose an established adult in a migrant household, then **Donate food to Lind** in that resident’s chores. The selected adult waits for two actual own grain sacks (F8 routines gather the real surplus automatically; manual harvest also works), collects one (leaving one at home), travels the entire inland route carrying it, delivers it to Lind’s separate gift store and walks home. The independent family consumes the gift on its real ration clock. F10 moves only the camera; neither it nor accelerated arrow pan changes the resident’s absence, cargo or travel time. One gift journey at a time; tax requests, larger groups and conflict are later stages. The new groves are scenic, not part of the 180 saved harvestable tree IDs. The previous coastline, all local coordinates, terrain sample spacing and saved work state remain unchanged. The separate farm setting takes artistic inspiration from [Fjäle in Ala](https://www.gotland-fieldschool.com/research/fj%C3%A4le.html); it is not an archaeological reconstruction.

The first visit spawns at a safe meadow position. Later visits retain the walking position and look direction. Strategy focus, orbit angle and zoom survive first-person visits. Walking stays on the meadow and slides around the house and limestone footprint. Losing window focus releases the mouse; returning to the window requires a click to resume navigation. Releasing the mouse or changing camera mode does not pause simulation. Close the window to quit from either mode.

## Harvest, store, build

Three trees contain **two log units each**. Nothing is harvested automatically. Click a crown in strategy view, click a numbered button, or press **1–3** to select one (the gold ground marker shows selection). Press **F** or **Harvest**. The worker walks to that tree, spends three simulation seconds felling it, and leaves a stump and two physical logs. Those same log entities are carried individually to the stockpile. Repeating the order cannot regenerate a tree or create more logs.

Press **B** or **Build rack** to order the single predefined timber rack beside the stockpile. It can be ordered before any wood exists: it waits. The worker picks up **stored** logs, carries each to the site and installs it. Each pickup removes that log from available storage. After two deliveries and three seconds of assembly, the crossbeam appears and the rack is complete. No resources are deducted merely for placing an order, and repeated orders never charge twice. One tree supplies this rack; harvesting all three leaves four log units in storage after construction.

Among timber jobs, the worker prioritizes supplying an ordered rack from available storage, then loose logs, then queued trees. Already-started work finishes before the next task is chosen. The HUD exposes the persistent worker ID, task, selected tree, time and material locations. Every unit is in exactly one state: **in tree, on ground, carried, stored, installed, owned home fuel or burned**; their sum stays six. Installed units are represented by the rack structure rather than duplicate log meshes. Camera switching does not spawn replacement entities or reset tasks, orders or stocks.

The timber chain has one founder by default, three fixed trees, one timber material and one fixed building site. The crop slice below shares that same worker and adds separate seed/grain accounting. It does not include free placement, advanced pathfinding, arbitrary worker assignment, durability, further construction recipes or multiple save slots. Routes are authored to stay clear of the existing house/limestone footprint; the small rack is an open prototype frame without its own collision. Restarting starts a fresh session; F9 restores the explicit F5 save. Tree yield, rack cost, dimensions and work durations are technical/art choices, not historical measurements.

## Architecture

- `art.rs`: shared rounded timber edges, shaped clothing/anatomy, continuous boat shell/deck/rails, bowed thatch and irregular matte foliage. These are rendering meshes, not simulation/collision geometry.
- `world.rs`: grass/pines/farmstead, daylight/sky/fog and shared shore/obstacle queries.
- `coast.rs`: continuous shore/meadow/shelf meshes, layered limestone and tiled PBR surfaces.
- `footpaths.rs`: original terrain-wear mask connects the pier, booth, yard and built farmsteads. Private approaches follow existing completed houses, including in older saves; the mask does not affect terrain heights or routes.
- `art/small_thatch.rs`: four original reed and timber roof profiles for the smaller farmsteads, with deep eaves, overlapping ridges and tied spars. Finish geometry inherits the actual construction visibility; collision, timber cost and saves are unchanged.
- `art/wattle.rs`: hand-woven rods and irregular stakes on the three existing sheepfold edges; the yard-side opening and navigation footprint are unchanged.
- `resident.rs` / `art_assets.rs`: first skinned resident study, saved-clock bone poses and embedded runtime art.
- `performance.rs`: low/high render settings, rolling CPU wall-frame statistics and a timed CSV benchmark. It never changes settlement resources or work.
- `camera.rs`: explicit camera-mode resource, independent strategy/first-person poses, collision-aware movement, focus and cursor policy. It never mutates simulation.
- `calendar.rs`: an accelerated four-season world calendar, sowing windows and exact nonwinter crop-growth time across long updates/year boundaries. It has no camera or presentation-clock dependency.
- `simulation.rs`: fixed-step worker tasks, finite tree/log states, construction state, field labour/transport and clock. The founder handles all jobs by default. N adds one helper, initially coastal; the resident bar can reassign him to woodland, fields, sheep, food or fuel. Shared work waits for a prior worker to finish. Coastal jobs retain one owner through their full transport cycle; all world clocks advance once per tick.
- `farming.rs`: repeatable crop cycles, explicit seed reservation and cumulative grain accounting, plus persistent field/crop/sack visuals. It reads the shared settlement/worker state; it never advances work in rendering.
- `livestock.rs`: deterministic bounded grazing, finite fleece state, the three-sided wooden pen and persistent sheep/wool visuals. Work and transport still belong to the shared worker.
- `fishing.rs`: finite raw/preserved fish, salting and persistent catch/table entities. The plank bench in `art/salting_bench.rs` holds those same real fish and salt pouches; it creates no stock or new navigation obstacles.
- `fishing_boat.rs`: shared fishing route, separate skiff, seated worker and oar poses. The low timber landing in `art/fishing_landing.rs` adds visible supports under the original steps, without changing the route or boarding heights.
- `coastal_work.rs`: a child module of simulation implementing physical catch, ingredient, output and home-food transport using the same worker and one-cargo rule.
- `hearth.rs`: owned firewood demand that advances only during calendar winter, a three-log home supply target and a persistent door-side wood rack. It consumes only actually delivered owned logs; transport belongs to the worker.
- `household.rs`: one household ID, its owned pantry and common grain/fish ration clock and a persistent visible storage rack by the house door. The worker is assigned to that household; supply movement belongs to the common worker task machine. Pure work progression has no camera/rendering/input dependency.
- `trade.rs`: a visitor with two finite salt pouches, an explicit two-wool price, physical handover and persistent visitor/salt visuals. Payment and cargo movement run in the common worker task machine. The open booth uses a single weathered, staggered shed-roof mesh (`art/booth_roof.rs`), independent of trade and navigation.
- `inspection.rs`: read-only live resident/home/boat panels, conservative foreground-aware strategy picking, native inspection navigation and compact/detail HUD state. UI choices are not part of the saved economy.
- `orders.rs`: selection, tree ray picking, keyboard/native UI button orders and focus/mode guards. It records intent; it never moves workers or grants material.
- `presentation.rs`: persistent worker/tree/log entities, axe motion, selection marker, construction parts, native Bevy 0.20 buttons and HUD reading shared state in `Update`. It does not advance the economy.
- `shipping.rs`: one finite outbound wool-collection voyage; waiting/arrival/loading/departure and original boat visuals read the shared settlement.
- `session.rs`: versioned full simulation snapshots, checked cargo/roster, atomic local save replacement, restore and simulation pause. Camera poses stay live.
- `main.rs`: plugin composition and window setup.

`FixedUpdate` advances material flow regardless of camera mode. `Update` presents the current state. Environment geometry and clothing are authored for this project; the residents’ head and hands adapt a documented CC0 anatomical base (see `assets/README.md`). Historical layouts, costumes and logistics timing are artistic/technical interpretations, not archaeological claims. Several small interactive props remain simplified prototypes.

## Validation

```sh
cargo fmt --check
cargo check --locked
cargo test --locked
cargo clippy --locked -- -D warnings
cargo build --locked
```

Eighty-two tests cover the complete material chain, waiting for missing timber, idempotent orders, finite yields, frame partitioning, authored traversable routes, preserved entity identities across camera changes, clickable-button activation, keyboard orders in both modes, input suppression on focus loss/mouse release, retained camera poses and existing collision. Checks also cover shore/pine collision, daylight, benchmark arguments and slow-frame percentiles. Crop tests cover seed use, premature/repeated orders, physical delivery, mixed timber/farming routes, frame partitions, focus guards and persistent field/cargo entities across camera changes. Sheep tests add deterministic grazing, held animals, fixed drop positions, finite fleeces, mixed workloads, pen collision and persistent animal/wool identities. Repeat-crop tests add three complete harvests, cumulative food/seed balance, live-stock overwrite guards, no recovery of consumed seed, and reused crop/sack entities across camera changes. Barter tests cover no-order/missing-payment waits, partial physical payment, finite offers, wool/salt conservation, single cargo, safe mixed-work routes, frame partitions and persistent visitor/cargo entities in both views. Five calendar/palette tests add exact season/year boundaries, partitioned nonwinter growth, winter crop/seed preservation, queued spring sowing, worker-independent runtime clocks, camera/sun independence and reused seasonal materials. Six firewood tests add owned-log consumption, winter-only/frame-partitioned demand, actual capped deliveries, no-order/nonmember guards, shared timber/building/crop/trade workloads and persistent log identities through two winters. The no-worker calendar test also verifies winter demand continues without a worker. Nine coastal-food tests add finite/duplicate catch guards, real ingredient requirements, staged salt/raw/output transport, unavailable-source waits, one shared grain/fish ration clock, member-only supply, frame partitions, mixed material/season/winter workloads, and persistent fish/salt/worker entities in both views. Five crew tests add guarded one-time recruitment, coastal-only assignment, handoff during catch/ingredient transport/salting/home transport, unchanged world/household/winter clocks, actual-source concurrent multi-chain work, carrier-specific projection for all five cargo kinds and persistent actors/cargo across camera changes. Native focus/cursor guards include J/K/P/L/N. Household tests cover owned-food consumption, waiting supply orders, physical delivery, ration timing/shortages independent of worker count, nonmember guards, mixed-work routes and persistent home/cargo identities.

Linux software-Vulkan smoke captures for this milestone are in `docs/screenshots/milestone2-*.png`. They document functionality; macOS/Metal performance still needs desktop testing.

### Manual smoke test (macOS or Linux desktop)

1. Start the app. The HUD shows six units **in trees**, zero stored/installed, an idle worker and a rack that is not ordered. Wait: no material should appear automatically.
2. Click the **Tree 1** and **Harvest** buttons (or press **1**, **F**). Order **Build rack** immediately, before any timber reaches storage. The rack must wait for timber.
3. Observe the worker reach the selected tree and swing the axe. After felling, its crown disappears, the stump remains and two logs appear. The worker picks up one; it disappears from the ground and is visibly carried.
4. Press **Tab** while carrying. Verify the same worker ID, task and material counts. Follow the worker on foot. It unloads at the stockpile, later picks up stored timber and carries it to the rack. Two installed posts and then the finished crossbeam demonstrate delivery and assembly.
5. Return with Tab: the original strategy pose returns. Try ordering **F/B** from first person while the mouse is captured. Escape opens the pause menu and releases the mouse; Continue returns to the same view with mouse released, F/B should then do nothing until recaptured. Focus loss must release the mouse and suppress orders until recaptured.
6. Reissue harvest for the felled tree and build for the completed rack. No additional logs or costs should appear. Select the other two trees and order harvest; after all work finishes, **stored = 4, installed = 2**, the sum of all locations remains six, and the worker idles.
7. Existing walking/house/limestone/shore collision, camera pan/orbit/zoom and Escape should open a pause menu, and a window-close request should ask before exiting.

## First crop cycle (next scoped milestone)

A single tilled plot lies southeast of the house. Press **O** or **Sow field**. The existing worker collects the four initial seed units from the stockpile, carries their sack around the house via the southern approach, and spends four simulation seconds sowing. Each seed batch moves from **stored → carried → used** exactly once. Until that actual work completes, the field cannot grow.

The crop then grows for **30 simulation seconds**, visibly rising and changing from green to gold. It does not reap itself. Wait for **ripe** in the HUD and press **R** or **Reap crop**; premature orders are rejected with feedback. After walking back and four seconds of reaping, the worker leaves four finite grain sacks at the field and carries each separately to the stockpile. Each sack slot is either **unproduced, on the field, carried, stored, in the home, consumed or saved as seed**. The HUD shows those material counts separately from timber. No grain is credited merely for issuing an order, and repeating O/R cannot recreate seed or duplicate grain. Another sowing requires a real saved seed batch, as described below.

Among production tasks, timber delivery/building, loose logs and ordered trees retain their existing priority; grain hauling and field work follow. An ordered home firewood top-up has first priority when timber is stored and the home stack has room. When V is ordered, saving one seed sack follows. When H is ordered and grain is already stored, the worker then supplies the home before accepting another production task. A current task completes before another is accepted. Farm travel uses the southern stockpile approach rather than crossing the house. Crop growth advances with the fixed simulation even when the worker is busy elsewhere or either camera is active. **T/Y change presentation sunlight only** and never speed up, pause or reset crops. Without V, only the initial sow/harvest cycle is available. With saved seed, O can order the next sowing after harvest; restarting resets the session.

This is one field and one founder by default, with illustrative grain geometry and arbitrary seed/yield units. The crop slice does not implement species-specific cultivation, multiple households, free field placement or saved games. The household slice below adds abstract food use from delivered grain. The separate sheep slice below adds only bounded grazing and fleece transport. The short growth/work durations are testing choices, not agricultural or historical measurements. Earlier milestone-3 benchmark results remain a record of that earlier scene; no new hardware performance claim is made for the crop slice.

Screenshots: [ripe plot in strategy](docs/screenshots/milestone4-ripe-strategy.png), [the same plot in first person](docs/screenshots/milestone4-ripe-first-person.png), and [completed delivery](docs/screenshots/milestone4-stored.png).

### Crop smoke test

1. Start a fresh session. Verify four seed units stored, no grain produced and an unplanted field. Wait: nothing should grow automatically.
2. Press O twice. Follow the same worker carry the seed sack, sow, and return through the southern approach. The initial stock moves to carried, then used; it must not be charged twice.
3. Press R before the crop is ripe: no harvest should start. Pause sunlight with T, advance its hour with Y and switch cameras with Tab. Crop growth must continue, with the same worker/entity IDs and stocks.
4. At ripe, press R twice. Observe reaping, ground sacks, one carried sack at a time, and four sacks eventually stored. Repeated O/R after completion must not add resources.
5. Repeat while also ordering tree felling and the rack. Timber must still produce six total units, install two and store four after all three trees are harvested; grain remains exactly four in storage. The automated test also checks every sampled route stays walkable.

## First sheep and wool chain

Two original stylized sheep occupy the small three-sided wooden pen northeast of the house. They walk between patches, stand with heads down to graze, and step through short turns using deterministic **simulation time**. The pen keeps both paths bounded. The pen's south side is open; its visible side/back rails block walking. They are the same persistent animal entities in both camera modes. Their grazing motion does not yet consume a grass/forage inventory.

Press **C** or **Shear sheep** to order both unshorn animals clipped. Ordered animals hold their current positions until the existing worker reaches them; nothing is teleported to a separate scene. The worker goes via the southern stockpile approach and the east side of the house, enters the open pen, spends four simulation seconds clipping, then carries the two visible wool bundles individually to storage. Loose wool is collected before starting the next sheep. The shorn sheep has a smaller/darker coat and resumes its grazing motion; dropped bundles stay at their own fixed locations.

Each sheep supplies **two wool units once**, four total per session. Each unit is exactly one of **in fleece, on ground, carried, stored or owned by the trader**. C does not immediately award inventory, cannot interrupt a cargo delivery, and cannot reclip an already shorn animal or duplicate resources. By default there is one worker: current tasks finish, timber/farm priorities remain ahead of sheep work, and simulation continues through Tab/T/Y. Restarting starts a fresh session; F9 restores the explicit F5 save. No wool regrowth, feeding, health, breeding, lambs, milk, meat or spinning is implemented. The later barter step below adds one fixed wool exchange. These animals are generic interpretations, not a claim to reconstruct a particular historic or modern Gotland sheep breed; yields and work times are technical choices.

Screenshots: [initial flock](docs/screenshots/sheep-flock.png), [shared storage in first person](docs/screenshots/sheep-wool-first-person.png), and [completed wool delivery](docs/screenshots/sheep-wool-stored.png).

### Sheep smoke test

1. Start fresh. Inspect the two grazing sheep and the open south approach. The HUD should show zero shorn, four wool units in fleece, and none on ground/carried/stored. Wait: no wool should appear automatically.
2. Press C twice. Follow the same worker around the house into the pen; queued sheep hold still. After clipping, its coat changes and two physical bundles appear. The animal resumes grazing without moving those dropped bundles.
3. Press Tab during pickup/transport. Confirm the same animals, worker ID, tasks and material counts. Observe one carried bundle at a time; storage increases only after unloading.
4. After both animals are clipped and all trips finish, expect **shorn = 2, fleece = 0, ground = 0, carried = 0, stored = 4**. Press C again: stock must stay four, and neither coat regrows.
5. Repeat while ordering timber and crops. No worker clone or extra cargo should appear, the pen fences should block walking, and all chains must use the clear southern/eastern approach. Automated tests cover this combined workload, persistent visual IDs, fixed drop positions and resource accounting.

## First household and food supply

The existing worker belongs to **Home 1**, the coastal farm. Press **H** or **Supply home** to place a standing supply order. It can be ordered before planting; it waits for actual **stored grain**, and does not create or spend seed, timber, wool or grain merely for placing the order. Repeating H does not queue duplicate deliveries. Stored food supply has priority over starting a new production job, while the current task and cargo delivery always finish first.

The same worker collects one stored sack at a time, carries it along the clear southern approach to the house door, unloads into the visible wooden pantry rack, and returns to the shared store. Its location changes **shared store → carried → owned home pantry → consumed**. It is never available in both inventories, and can only be used by its recorded household ID. The same persistent grain entities represent these locations; used sacks are hidden rather than replaced or respawned.

The household's common ration clock starts **only after the first real grain or salted-fish delivery**. It uses one pantry unit every **40 simulation seconds**, with the HUD showing remaining pantry units, total food used, missed ration intervals and time to the next use. If the pantry is empty at a due interval, the household reports **needs food**; stock never becomes negative, and no substitute material is eaten. Grain still on the field, in the shared store or carried by the worker cannot be consumed. Tab and T/Y do not reset or speed up this clock. The toolbar wraps into two rows so H remains clickable; the reserved UI area does not select trees through the buttons.

This is a foundation for household ownership and demand, not a complete family simulation. There is one home, a founder and an optional coastal helper, with no full family population model or autonomous household economy, mortality, work penalties, cooking, milling, baking, trade or interiors. Grain units stand in for prepared food; direct grain-to-ration use and the 40-second period are technical abstractions, not historical diets or household sizes. Without V, the field supplies four total grain units and food eventually runs out. The seed-reservation step below enables more crop cycles; further households remain later work. Without H/V, the earlier crop/wool/timber smoke tests retain their original stock outcomes.

Screenshots: [waiting supply order](docs/screenshots/household-supply-order.png), [delivered pantry and used food](docs/screenshots/household-pantry.png), [same counters in first person](docs/screenshots/household-first-person.png), and [empty pantry after use](docs/screenshots/household-empty.png).

### Household smoke test

1. In a fresh session, press H twice. Verify zero pantry units and zero used food; no inventory should appear while the supply order waits.
2. Press O to sow. At **ripe**, press R. Follow sacks from the field to the shared store and then, one at a time, to the door-side pantry. Seed is not used as household food.
3. Switch Tab while food is carried. The worker ID/home membership, sack and both inventory counts must persist. Pause the presentation sun with T; crop and food clocks continue.
4. After the first delivery, wait forty simulation seconds. A delivered unit disappears and **food used** increases. Across the whole harvest, grain on ground + carried + shared store + owned pantry + consumed must total four once reaping is complete.
5. After all four units are used, watch **needs food** and missed intervals increase without negative inventory or extra sacks. H cannot refill the pantry without a real source. Current timber/crop/sheep jobs still work; mixed workloads and the return path to the shared store are covered by automated tests.

## Coastal visual pass (milestone 3)

The small clearing now has a faceted limestone shore, opaque Baltic color bands and broken animated wave lines, wind-blown batched grass, a background pine group, a timber building with boards/door/gables/pitched roof, distance haze and warm late-afternoon sunlight. Terrain stays flat at the worker paths; camera walking follows the same irregular shore mesh with a dry-land setback and trunk clearance. House/limestone collision and all authored logistics routes remain in place. Decorative vegetation does not create harvestable resources.

**T** pauses the presentation sun; **Y** advances three hours so dawn, dusk and night can be inspected without waiting. New sessions begin at 10:00. One full visual day lasts 60 minutes of unclamped game time, giving 20 minutes before sunset. Night uses an artistic cool directional light and ambient floor matched to the camera exposure so paths, people and the coast remain visible. This clock changes lighting/sky/haze only; it does not change the economy or reset when switching cameras. See [visual references and interpretation limits](docs/visual-references.md), [strategy screenshot](docs/screenshots/milestone3-strategy.png) and [first-person screenshot](docs/screenshots/milestone3-first-person.png). The inland extension is a first step beyond the small stylized diorama; it does not yet implement the eventual 2×2 km map or weather. The separate gameplay calendar below adds a first seasonal simulation.

```sh
cargo run --release --locked -- --quality high
cargo run --release --locked -- --quality low
```

High (default) requests 180 grass patch positions and directional shadows; low requests 60 and disables those shadows. Positions inside obstacles or around the stockpile approach are omitted. Each patch has 28 crossed blades in one shared mesh; rocks, foliage and building boards also share mesh/material handles for Bevy's batching and normal frustum culling. Only grass transforms and wave-line transforms animate. This is a small bounded scene, not a general distance-LOD system. Standard Bevy raster rendering is used on Metal/Vulkan; no Solari/ray-tracing requirement is introduced.

**F3** toggles a panel with a rolling 240-frame window, mean frame time, weighted FPS and nearest-rank p95. The text refreshes at most four times per second. These are CPU wall intervals between frames, including scheduling/presentation/GPU waits, **not GPU timestamp measurements**.

### Reproducible performance runs

On Apple Silicon, run natively from a graphical macOS session; keep power mode, display resolution and thermal conditions fixed and stop other heavy jobs. The script builds release once, runs both quality levels and both fixed camera poses, saves hardware/build metadata, CSV samples and renderer logs, and fails if any run fails:

```sh
bash scripts/benchmark.sh /tmp/hafthi-metal-run1
```

The default is three repeats of each case, 10 seconds warmup followed by 30 seconds sampling at 1280×800, fixed 16:00 lighting, idle settlement and requested `AutoNoVsync`. The driver may still limit presentation. Leave the window foreground, do not resize or interact during sampling, and inspect renderer logs to confirm the adapter/backend. Report mean, p50, p95, p99 and sample count per run; keep cold/warm driver-cache conditions distinct. Compare matching cases across commits rather than quoting the HUD as a benchmark.

```sh
# One individual run; a missing/unwritable output path fails with a nonzero exit.
cargo run --release --locked -- --quality high --benchmark 30 \
  --benchmark-camera first-person --benchmark-output /tmp/first-person.csv
# Shorter matrix, useful for validating the measurement pipeline:
HAFTHI_BENCHMARK_REPEATS=1 HAFTHI_BENCHMARK_SECONDS=20 \
  bash scripts/benchmark.sh /tmp/hafthi-short-run
```

Benchmarking freezes the sun, skips warmup frames, exports every sampled wall-frame interval and exits after flushing the CSV. It exercises idle rendering, not the worst-case future settlement workload. Linux cloud software-Vulkan results and their limitations are recorded in [the performance report](docs/performance/milestone3.md). **Apple Silicon/Metal measurements remain unrun**; the portable measurement path is implemented, but this Linux host cannot validate macOS performance.

For the visual smoke check, inspect both camera modes, wind/water movement, T/Y and the performance panel; then repeat the seven-step harvest/store/build smoke test above. Changing light or quality must not mint resources or replace simulation entities.

## Direction and license

Future work: Gotland visual refinement, more construction recipes, independent households, winter food/fodder demands, more trade and Baltic shipping. Follow [AGENTS.md](AGENTS.md) and the scoped PR sequence in issue #1. Do not copy proprietary game assets or claim historical certainty without evidence.

A project license has not yet been selected. All rights reserved until the repository owner chooses one.

## Saved seed and repeat sowing

Press **V** or **Save seed** to place a standing seed-reservation order. Order it before the first harvested sack is supplied to the home. The worker waits for actual grain in the shared store, walks there and spends four simulation seconds preparing **one sack into one batch of four seed units**. The grain sack disappears only when this work completes; the stored seed sack becomes visible again. This conversion is an illustrative game ratio, not a historical yield or a claim that grain units and seed units have equal mass.

After an eligible firewood top-up, seed reservation takes priority over new food deliveries and production jobs, but never interrupts existing work or recovers food already sent to the pantry. V is idempotent and stays active across harvests; it saves **at most one sack from each harvest**. H can supply the other three sacks. Reserved seed cannot be eaten by the household. No resources appear just because an order was issued.

Once the field is harvested and a seed batch is stored, press **O** again. The worker carries and uses that actual batch. Growth resets to zero and the crop grows through the same 30-second cycle; sowing/reaping remain manual orders. Existing grain in the field, shared store, cargo or pantry stays intact while the new crop grows. **R is rejected until the crop is ripe and all previous grain has been consumed or saved as seed.** Wait for those stocks to clear, then press R again. This bounded prototype reuses the same four sack entities only after the old contents are spent, rather than overwriting inventories or accumulating hidden entities. A ripe crop does not rot while it waits.

The HUD shows total **harvests**, total **seed batches saved**, and whether seed saving is ordered. Across every completed harvest, `4 × harvests = live grain (field + carried + shared store + pantry) + total food used − fish meals used + seed batches saved`. Each saved sack becomes one sowing batch; the separate seed counters show the current batch stored, carried or used. After three complete cycles with V/H, twelve produced sacks account for nine meals and three saved seed batches. Without V, the previous four-meal finite cycle still behaves as before. Ordering V after every sack has already reached the home cannot recover those sacks; restarting is the only reset.

This remains one field and one home, with a founder and optional coastal helper. It adds no automatic sowing/harvesting, general stockpile capacities, seed-saving cancellation, seed-quality loss, crop varieties or historical agricultural calendar. A food shortage can still occur while work or the next harvest waits; there are no starvation/work penalties. The fixed four-sack limit and accelerated timings are prototype rules.

Screenshots: [saved seed and remaining grain](docs/screenshots/seed-reserved.png), [same counters in first person](docs/screenshots/seed-first-person.png), [ripe crop protecting old pantry stock](docs/screenshots/seed-protected-pantry.png), and [second harvest with another saved seed batch](docs/screenshots/seed-second-harvest.png).

### Repeat-crop smoke test

1. Start fresh, press V twice and H, then O. No grain or replacement seed should appear before the real crop work.
2. Wait for ripe, then R. Follow the first sack into shared storage: the worker prepares seed before home deliveries. Verify four stored seed units, **seed batches saved 1**, and at most three sacks available for food.
3. Press O once the saved seed is stored. Follow the seed sack back to the field. Growth starts at zero while old pantry/cargo stocks remain; pressing O again cannot charge or duplicate seed.
4. Switch Tab during carrying/growth. The same worker, seed, crop and pantry counters persist. T/Y still affect sunlight only.
5. If ripe while old grain remains, press R and verify the refusal leaves stocks intact. After the three old units have been eaten, press R again. **Harvests 2** must yield four new sacks, then one saved batch and three further meals, without resetting cumulative food use. Repeat O/R for a third crop.
6. In a separate fresh session, omit V: H/O/R still deliver four meals, and O must be refused after they run out because no seed was saved.

## Shore barter: wool for salt

An open timber **trade booth** on the southwest shore holds **two pale salt pouches**. Press **J** or **Barter wool/salt** to order a standing exchange. Press **C** to shear and store wool if needed. A new exchange waits for **two actual stored wool bundles** and one remaining salt offer.

The worker makes a separate trip for each wool bundle, setting it down at the booth. After the second physical handover, one of the existing salt pouches becomes paid. The worker picks up that same pouch and carries it back to shared storage: **offered → paid → carried → stored**. A pouch in transit is not counted as stored. Watch the original salt and wool meshes move in either camera view; the booth has separate low mats for both and an open approach for the worker and player.

Repeated J orders cannot duplicate or refill an offer. Each round trades at most four wool bundles for two pouches. Without J, shearing still leaves the wool in shared storage. Existing saves preserve the exact same trade state, cargo and routes; only the station has changed. The in-game ratio, salt pouch size and booth are original illustrative choices, not a reconstruction or a claim about Gotlandic prices around 900 CE.

Firewood top-ups, seed saving and home food supply keep priority over starting a new trade. The coastal food chain can use stored salt to process fish; the cargo vessel can later take the paid wool aboard. Camera changes and sunlight controls do not alter orders, price, stocks or cargo. There is no separate merchant workforce, currency or negotiation.

### Barter smoke test

1. Start fresh. Verify **offered 2 / paid 0 / carried 0 / stored 0**, and no wool at the booth.
2. Click J twice before shearing. Nothing should be delivered and no salt should be granted. Press C and follow the existing wool bundles into shared storage.
3. When two bundles are stored, watch one carried to the booth. After only one handover, both salt pouches must remain offered. The other wool bundle is then carried separately.
4. After the second handover, watch paid salt move to carried and then stored. Press Tab during transport: the worker ID, cargo and inventories persist. Switch back; the strategy pose is retained.
5. Let both exchanges finish. Verify **booth wool 4**, **salt stored 2**, all other wool/salt transport counts zero and both sheep shorn. The booth's display is now empty of salt; four wool bundles remain there.
6. Repeat J/C. No additional wool or salt should appear. In a separate session without J, C should still leave four wool in shared storage. H/V/O/R and timber construction remain available; mixed-work/material invariants are covered by tests.


## First seasonal calendar

The HUD now shows **year, season, seconds until the next season and the sowing window**. A new session starts in **year 1, spring**. Each season lasts **120 simulation seconds**, in spring → summer → autumn → winter order; an accelerated year lasts 480 seconds. This calendar advances once per world fixed tick even with no worker. Tab, released mouse capture, camera motion and T/Y do not pause, skip or reset it. T/Y still operate only the separate presentation sun; this prototype does not synchronize a solar year with the visual day.

**New sowing work starts only in spring or summer.** O can still queue a valid sow order in autumn/winter: seeds stay stored and the worker can take other jobs while waiting. When spring opens, the order becomes eligible under the normal fuel/seed/food/trade/timber priorities. Already started sowing/seed transport finishes even if autumn begins during the trip; it is never cancelled halfway and seed is never refunded or duplicated.

A planted crop grows at its existing rate in spring, summer and autumn. **Winter pauses growth**, preserving its phase, progress and planted seed. At the next spring, growth resumes from that progress. Long updates integrate only the actual nonwinter time, including updates across multiple seasons/years. A ripe crop can be reaped in any season if its previous grain slots are resolved; it does not rot. Food consumption, timber, wool, trade and cargo transport keep running through winter, with all existing inventory/ownership rules intact.

Meadow and grass materials shift from spring green through a drier summer and warm autumn to muted winter tones. The existing meshes and material handles are reused; no landscape/cargo/inhabitant entities are respawned at a season change. Pines remain evergreen. This is a stylized palette, with no snow, ice, changing day length, weather, seasonal mortality, fodder, sheep regrowth or crop failure yet. Spring/summer sowing, overwinter survival and the accelerated 120-second seasons are game rules for a generic crop, not a reconstruction of Gotlandic agronomy around 900 CE.

Screenshots: [spring calendar](docs/screenshots/calendar-spring.png), [same clock in first person after a sun change](docs/screenshots/calendar-first-person.png), [autumn palette](docs/screenshots/calendar-autumn.png), and [queued autumn sowing while timber work proceeds](docs/screenshots/calendar-queued-sowing.png).

### Seasonal smoke test

1. Start fresh. Verify year 1 spring, sowing open and approximately 120 seconds remaining. Press T to freeze the sun and O to sow. The calendar and crop still progress.
2. Switch Tab and return; time, worker and inventory persist. At simulation 120 seconds, summer begins and the meadow/grass palette changes. Y shifts the sun without changing the season.
3. In a fresh session, leave the field unplanted until autumn (240 seconds). Press O twice: the sow order waits, all four seed units remain stored and no crop grows. Other ordered timber/sheep/trade jobs can proceed.
4. At winter (360 seconds), sowing remains queued. At year 2 spring (480 seconds), the worker can collect that same seed batch and sow without a second order.
5. For an existing growing crop, winter holds its progress and spring resumes it; the automated tests check this boundary exactly. Ripe harvests and home rations remain possible in winter, with no season-driven inventory gifts or reset.


## Winter firewood

Press **K** or **Supply firewood** to place an idempotent standing supply order for Home 1. It waits for **stored timber** and keeps at most **three owned logs** in the new wood rack beside the door. It does not automatically fell a tree: use **1–3 / F** for the existing harvesting jobs. The worker picks up one stored log, carries it along the southern approach, unloads at the house, and returns to shared storage before choosing another task. Its location changes **stored → carried → home fuel**, using the same existing log entity. A nonmember cannot deliver fuel to this home.

The household uses **one delivered owned log every 40 calendar-winter seconds**. Demand starts at winter, even if no wood has been delivered; it does not wait indefinitely for a first delivery. Spring/summer/autumn pause the fuel clock completely. Long updates use the calendar's actual winter time across year boundaries. Food and work clocks keep their existing rules; Tab/T/Y and worker count do not affect fuel timing. Shared stored logs, carried logs, installed building material and another home's logs cannot be burned.

At a due interval with fuel, one owned log becomes **burned** and its mesh hides while its entity ID persists. At an empty due interval, **missed** increments without negative inventory or eating another resource. The HUD reports home fuel, target, burned units, missed intervals and the time until the next use in *winter seconds*. Outside winter it reads **winter demand paused**; during winter an empty stack reads **needs firewood**. This is demand/inventory feedback, with no simulated room temperature, actual fireplace/fire effect, health damage or work penalty.

When K is ordered and there is room, a firewood top-up precedes new seed, food, trade and production jobs; current work/deliveries finish first. The cap leaves surplus in shared storage until winter creates room. Fuel competes with building materials: timber already delivered home is unavailable to the rack, and installed timber cannot be reclaimed as fuel. For a fresh all-three-tree run with B/K, the six units end up as **two installed, three home fuel and one shared surplus** before winter. During winter the last surplus can refill the home stack. Across two winters, four logs can burn and two fuel intervals are missed; the installed two remain intact. Without K, earlier timber smoke tests still leave four stored logs after construction, and winter shortages alone do not change those stocks.

Tree yields remain finite: there is no regrowth, extra fuel source, splitting/drying step, charcoal production, free delivery, cancellation or transfer back from the home pile. Raw timber units stand in for prepared firewood; the 40-second rate, three-log target and visible rack are technical/artistic choices, not documented medieval fuel quantities, thermal behavior or Gotlandic hearth architecture. The rack is a small nonblocking prop; no building/interior/fire safety reconstruction is claimed.

Screenshots: [waiting firewood order](docs/screenshots/fuel-waiting.png), [three home logs plus two installed and one shared](docs/screenshots/fuel-stocked.png), [same counts in first person](docs/screenshots/fuel-first-person.png), and [winter burning and refill](docs/screenshots/fuel-winter.png).

### Winter-fuel smoke test

1. Start fresh. Click K twice before felling: the order waits, home fuel stays zero and no wood appears. All six units remain in trees.
2. Order B and all three trees with 1/F, 2/F, 3/F. Follow real logs into shared storage, then one at a time to the home rack. The carried log is not owned fuel until unloading.
3. Switch Tab during delivery. The same worker and log persist. During spring/summer/autumn the **burned** counter stays zero. Before winter and after work finishes, verify installed 2 + home fuel 3 + shared 1 = 6.
4. At winter (simulation 360 seconds), the countdown starts. At 400 seconds, a delivered log disappears and burned increases to one; the standing order can replenish from the shared surplus. After the first winter, burned 3 + home fuel 1 + installed 2 = 6.
5. During year 2 winter, only that last log can burn. The remaining two due intervals report shortages. No installed timber, grain, seed, wool or salt is consumed as fuel. The automated mixed-chain test checks this full two-winter result and every sampled material/route balance.


## Coastal food: catch → salt → supply home

This package links three playable steps using the existing resident worker, finite traded salt and common household pantry. **P / Fish** places a standing order for this session's **four-fish catch allowance**. The worker walks to the small landing, boards, rows out into the shallows, and spends eight simulation seconds fishing. The same worker rows home with the actual catch, steps ashore and takes it to storage. The little rowing boat is separate from the shore trade booth. Every fish has one persistent entity: uncaught fish are hidden, then the actual caught fish is visible aboard and after landing. The boat, rower and oars reflect the same saved worker and simulation time in both views. Old saves already fishing from shore can finish that catch once; later trips use the boat. Repeating P cannot reset the four-fish salting allowance; the separate fresh-food routine below can be toggled. No fishing population model is claimed.

**L / Salt fish** places a standing processing order. It waits for **two stored raw fish and one actually stored salt pouch**. Salt still offered/paid at the visitor or carried from a trade is unavailable. Obtain salt using **C** for wool and **J** for the existing barter chain. Fishing and salting can be ordered before salt exists; they wait rather than granting ingredients. With no L, caught fish remain raw in storage.

The worker carries the salt pouch to the new table near shared storage, then brings each raw fish separately. Ingredients remain visible at the table during **six seconds of salting work**. Only after that work completes does the salt change to **consumed** and the two fish become salted output. Each output fish is then carried separately back to shared storage. Salt is never simultaneously in shared storage, in cargo and at the table, and one worker never carries multiple ingredients at once. A batch finishes transport before a fresh unrelated job is chosen. Raw fish are blue-gray; salted fish have warm brown bodies.

**H / Supply home** now also transports stored salted fish, one at a time, to the owned pantry. Fish at the salting table or in transit cannot be consumed; raw fish are not a ration in this prototype. The household uses **one shared 40-second ration clock** for both grain and fish, starting on its first actual delivery of either. Each due interval consumes one owned unit, preferring grain when both are available; fish do not create an extra ration timer. The HUD shows total food used and the fish subset. `grain meals used = total food used − fish meals used`, so the previous grain/seed balance remains auditable. A fish-only household can start and eat without planting a field.

### Regular fresh fish for the household

The original four fish remain reserved for the coastal salting-and-trade
round. **P / Fish** also switches independent fresh-food trips on or off.
The existing coastal helper rows farther offshore after the four original
fish are caught, brings one real fresh fish back to household 1, and resumes
when the previous meal is eaten. Fresh fish do not consume salt or overwrite
any of the trading fish. A full fresh slot prevents duplicate trips; stopping
the order never abandons a catch already at sea. Older saves with fishing
ordered, an active helper, and F8 routines on can start the extra trips after
their existing work. No new boat or worker is added in this step.

Four raw fish plus the two finite traded salt pouches yield **two processed batches and at most four fish meals**. Fish across uncaught/raw/processing/preserved/carried/home/eaten stages total four. Processed fish (table + preserved cargo + stored + home + eaten) equal `2 × completed salting batches`; consumed salt equals completed batches, at most two. Used fish and salt meshes hide but retain their entity IDs. Repeated P/L/H, Tab or T/Y cannot replenish the four salting fish, salt or eaten food. The separate fresh catch has its own one-meal slot.

The HUD's **raw** count combines fresh fish at the shore and raw shared storage; **processing** means raw fish at the table; **preserved** combines salted output at the table and shared storage. The distinct **carried**, **home** and **eaten** counts cover later locations. These buckets sum to four with uncaught. Salt now also shows **table** and **used**. Ingredient/output transport and its exact location are visible in the worker's task line.

In the default solo mode, task priorities are: eligible home firewood top-up, seed saving, grain home supply, salted-fish home supply, ready salting batch, available barter, timber work, crop work, sheep work, then new fishing trips. Current tasks always finish first; a salting batch delivers all its output before switching jobs. Supply requires membership in the destination home. Routes use clear southern approaches and an offset work position beside the table. The salting table is a small nonblocking prop, like the existing racks. Fishing/processing continue through winter; the existing crop and firewood season rules are unchanged.

This is one authored fishing route, four finite fish and one two-fish recipe. It adds no specific species, catch seasons, ecosystem, spoilage, drying/cooking, food quality/temperature, disease or safety simulation. Salted output is the only implemented fish ration; this does **not** imply that fresh fish was historically inedible or that salting takes six seconds. Recipe ratios, gear, colors, catch limit and durations are original technical/art abstractions, not claims about Viking Age Gotland's fishing methods, diets or salt use. The open hull is original and clinker-inspired. The [Swedish History Museum's Bulverket-based reconstruction](https://historiska.se/en/explore-history/history-hub/krampmacken-a-reconstructed-viking-ship/) is local comparative context, not evidence for the exact form, size or dating of this fictional fishing skiff. Imported salt retains an unspecified origin. Restarting starts a fresh session; F9 restores the explicit F5 save.

Screenshots: [actual catching](docs/screenshots/coastal-catch.png), [four raw fish waiting for salt](docs/screenshots/coastal-raw-stock.png), [table ingredients during salting](docs/screenshots/coastal-salting.png), [first home delivery](docs/screenshots/coastal-home.png), [same pantry in first person](docs/screenshots/coastal-first-person.png), and [four meals completed](docs/screenshots/coastal-finished.png).

### Coastal-food smoke test

1. Start fresh. Click P and L twice, then H. The worker catches four fish individually, but with no salt there must be no salted output, consumed salt, pantry food or used meals. The processing order waits.
2. Press C and J. Follow the wool to the visitor and the salt back to shared storage; offered/paid/carried salt alone must not start a batch.
3. Once one pouch is stored and two raw fish exist, follow salt and then both fish separately to the table. Before the six-second job finishes, the pouch is still at the table and no preserved output exists. On completion, used salt increases by one and exactly two fish change stage.
4. Follow both output fish back to storage, then H deliveries to the home. Switch Tab during ingredient or meal transport; entities, counts, membership and the one ration clock persist.
5. Let both batches and home meals finish. Verify fish eaten 4, salt used 2, trader wool 4, no live raw/preserved/cargo/home fish, and total food used 4 in this fish-only session. Repeated P/L/H cannot create more goods. Ration shortages may grow once food is exhausted.
6. In a separate session without H, preserved fish stay stored; without L, fish stay raw. With grain and fish delivered, only one owned unit is eaten per 40 seconds, grain first. Automated tests additionally mix two crops, timber construction, winter firewood and the complete real-source fish chain.


## Two residents and coastal work allocation

Press **N** or **Invite helper** once to add a blue-clad coastal worker to the **same Home 1** as the green-clad founder. The helper walks from the shore approach to the shared store before taking work. Repeated N cannot add a third resident, replenish stocks, reset clocks or replace the founder. A fresh session remains solo until N, preserving the earlier smoke-test behavior.

By default the founder handles land work and the helper takes **P fishing, L salting and H salted-fish delivery**. Select Austain (R2 in the resident bar) to assign **Woodland, Sow, Harvest, Shear, Bring food, Bring firewood, Fish or Send fish to salting**. He finishes an existing cargo or catch before switching. Each shared land-work category has only one active worker, while the founder may continue other jobs; select that same category on the founder to hand it back. The helper handles already-paid salt when required so an exchange does not strand cargo. His assignment is saved; older saves retain coastal work until reassigned. The existing global orders still request work; role assignment decides which resident performs it. The helper prioritizes fish home supply, then ready salting batches, then new catches. Both can work/move/carry simultaneously, with at most one cargo per resident. The shore trade booth adds no resident to the workforce. Idle residents stand at separate store-side positions.

If N is ordered while the founder is already doing a coastal job, that job stays with the founder through its complete catch/delivery, processing batch/output transport or home delivery/return. The helper waits for that job to finish, then takes future coastal work. A shared coastal-job owner prevents both residents selecting the same fish or ingredients during this handoff. The founder never abandons cargo at recruitment. Barter still belongs to the founder, so fish processing waits for actual salt returned to shared storage while the helper may catch/store raw fish in parallel.

Each resident has a stable ID, home membership, role, position, task and cargo. The HUD shows the founder and the helper separately and reports which resident currently holds coastal work. Actor bodies and each carried log/grain/wool/salt/fish follow their correct resident in both camera modes, rather than using a single-worker rendering shortcut. Cargo and the original resident retain their entity IDs at recruitment and later camera changes; only the new resident/model are created once.

Calendar, crop growth, household meals and winter fuel still advance **once per world fixed tick**, not once per resident. Both belong to one abstract household: its existing 40-second meal/fuel rules remain unchanged. This step adds labor capacity, not demographic nutrition, wages or individual hunger. It has a free one-time invitation, two residents with selectable helper duties and no uninvite, arbitrary worker pool, independent second home, path congestion or resident collision/health/mortality simulation. Colors, arrival and role split are fictional game choices, not a reconstruction of Gotlandic household size or labor customs.

Screenshots: [solo catch already underway](docs/screenshots/crew-solo-job.png), [recruitment with the original job still held by the founder](docs/screenshots/crew-handoff.png), [log and fish carried by different residents](docs/screenshots/crew-parallel-cargo.png), [both residents in first person](docs/screenshots/crew-first-person.png), and [finite economy completed with two residents](docs/screenshots/crew-finished.png).

### Crew smoke test

1. Start solo. Press P, wait until the founder begins walking/fishing, then click N twice. Verify one blue-clad helper appears, the founder ID persists, and the crew count becomes two.
2. While the founder still holds the first coastal job, the helper walks in and waits; no second fish is caught from the same slot. After the founder stores that catch and completes the job, future coastal work transfers to the helper.
3. Order trees/building or C/J while P/L/H remain ordered. Observe the green founder doing farm/barter work and the blue helper fishing at the same time. Salt still has to be traded and returned; allocation grants no goods.
4. Switch Tab while either carries cargo. Both residents, tasks and their own carried goods persist. Watch a salt pouch follow the founder when coming from trade, then follow the helper when transported to the salting table.
5. Let fish processing and meals finish. Finite totals are still four fish, two used salt and four trader-owned wool. With two crop harvests, total food used can reach ten (six grain + four fish); world time and ration periods must not double.
6. Repeat in a fresh session without N: the original founder still performs the entire chain. Automated tests also invite during raw-ingredient hauling, salting and fish home delivery and verify full material/cargo balances across two winters.

## Save, restore and pause

**Space** pauses/resumes settlement work, recruitment, grazing, crop growth, seasons, food and winter fuel clocks together. The status panel above the order bar says **PAUSED** or **RUNNING**. Camera movement, Tab, order queuing and the separate T/Y presentation sunlight remain usable. Orders issued while paused begin when resumed. Focus is required for session keys; first-person mouse capture is not.

**F5** writes one local save slot, `hafthi-save.json`, in the working directory (the repository root when using the command above). It replaces the previous successful save. **F9** loads that slot and always leaves the simulation **paused**; press Space when ready. Esc opens a modal pause menu: Continue restores the previous paused/running state, Save game writes the same F5 slot, and Quit game opens a separate confirmation with Save and quit, Quit without saving, and Back. A native window-close request goes to the same confirmation; a failed save never exits. In first person Esc releases the pointer; Continue leaves the camera in the same view, with the pointer free until recaptured. Game and presentation input are blocked while the menu is open. No automatic loading or saving occurs at startup/exit. Missing, truncated, damaged or unsupported-version saves show an error in the status panel and leave the current session untouched.

The snapshot includes both residents' stable domain IDs, roles, positions, tasks, partial work timers, carried item slots, exclusive coastal ownership, pending orders, every material location, processing/crop progress, calendar and household/fuel timers, counters, and presentation sunlight. Loading retains the current camera view, selected tree and render quality. Existing resident ECS entities are reused by domain ID; the helper and its visible body are removed/created as needed when moving between solo and two-resident saves. Bevy entity numbers are runtime details and need not survive restarting the application.

The versioned JSON envelope contains a checksum of its serialized payload to detect accidental damage; hand-editing saves is unsupported. Writes use a temporary sibling file, flush it and rename it over the slot only after successful encoding/writing. A pre-existing `.tmp` file causes an explicit failure and leaves the previous slot untouched; after an interrupted save, remove that stale temporary file before trying F5 again. The slot and temporary file are gitignored. This is a single desktop slot, with no migration promise for future format versions, cloud sync or save browser.

Manual check:

1. Press P, N, C, J, L and H; optionally queue timber/crops too. During a visible delivery, press Space. Check that time, food timers, positions and cargo stop while Tab and camera movement still work.
2. Press F5. Resume with Space and let jobs progress. Press F9: the earlier time, tasks, inventories and carried item return, paused. Press Space and watch the delivery continue.
3. Quit and restart with `cargo run --release --locked`, then F9. Verify the same saved cargo/crew and resume. A new launch otherwise starts fresh.
4. Save a solo session, invite the helper, then F9. Verify the helper disappears and one founder remains. Repeat loading a two-resident save and verify exactly two residents, without duplicate bodies.

Six snapshot tests check uninterrupted versus restored continuation throughout busy two-resident chains, exact timer/cargo round trips, atomic file failure and damage/version rejection, pause with live camera changes, focused session input, and both domain/visual roster restoration including helper children.

## A separate source of craft wool

Actual shearing leaves one small patch of loose wool near the sheepfold.
It is saved where it fell and is not one of the four wool bundles that pay
for salt and go aboard the collection boat. The Boat card lists it separately.
The original sheep, shearing order, delivery route, and full trade allotment
still work as before. Older saves never receive a batch retroactively; it
appears when the source sheep is next actually clipped. The next trade
round never overwrites it. Choose **Gather craft wool** on a settled adult
with the Weaving specialty; this queues a physical fetch even with F8 off.
It waits for clipping and existing work, reserves the single batch, then
the selected adult carries it to their own farm. It remains raw material,
not prepared fibre, thread or cloth. Other adults retain their normal chores.

The Fröjel excavations found [spindle whorls and needles](https://www.gotland-fieldschool.com/research/fr%C3%B6jel.html)
associated with textile work. Reserving one small batch like this is a
gameplay choice, not a reconstruction of a specific excavated practice.

## First outbound wool collection

After **U**, the Boat panel and the on-screen status show the next part of the
actual trade chain: order barter (**J**), shear sheep (**C**) if more wool is
needed, or wait for a delivery already in progress. The vessel still waits
for all four paid wool bundles and for paid salt to reach storage.

This package connects **arrival → physical loading → departure** to the existing wool/salt trade. **U / Boat** requests one collection voyage. The boat waits off scene until **all four wool bundles have actually been delivered to the shore visitor and both paid salt pouches have been carried back** (or subsequently used for salting). Missing fleece, stored wool or incomplete payment cannot summon a usable cargo. C and J remain the orders for obtaining/trading wool; U grants no wool, salt, payment or extra harvest.

The boat approaches an authored southwestern landing over **20 simulation seconds**, then waits without a deadline. The resident assigned to coastal work carries each of the booth's existing bundles from the wool mat to the dry-land handover point, places it aboard, and returns to the booth before choosing more work. The founder performs this if solo; an invited coastal helper takes it after completing any current coastal job. Home fish supply and salting retain priority. Carrying uses the same worker cargo slot and the same four persistent wool meshes. They move from **trader → carried → aboard → exported**. This is forwarding the booth's already-paid goods, with no second sale or reward.

Only after **all four bundles are aboard** does the boat depart, taking another 20 simulation seconds. During departure, the actual cargo travels with the hull. At the end the hull and exported bundles hide; their entities remain. Repeating U never creates another boat, replenishes fleece or resets the two-pouch offer. The boat status panel reports waiting/arrival/loading/departure/completion and aboard/exported counts. All movement and material transitions use the fixed simulation clock, so Space pauses sailing and loading; Tab leaves them running. F5/F9 preserve the voyage's exact elapsed time, cargo locations and any resident mid-delivery. Existing PR #16 saves load with an unrequested voyage; the save format version stays 1 for this additive field.

The handover plank and mooring posts are authored scenery, not a costed building recipe. Residents stop on the existing walkable shore; they do not board a moving boat or walk on water. There is no shipbuilding, simulated sailor labor/rowing/wind physics, passenger transport, navigable route map, repeat trade, imported cargo or new household in this slice. The visitor remains the shore-side contact after departure. Vessel dimensions, route, free collection, capacity and timings are fictional gameplay/art choices, not a reconstruction of a named Gotlandic ship, harbour, wool cargo or trade route circa 900 CE.

Manual check:

1. On a fresh session click **U: Boat** twice before ordering any wool. Verify the boat waits for trade, wool/salt counts do not change, and no extra boat appears.
2. Order C and J; optionally N, P, L and H. Watch four wool bundles reach the visitor and the two real salt pouches return. Only then does the boat approach. Zoom out with E or pan toward the southwest with the arrow keys to follow it.
3. Follow the coastal resident between the visitor and southwestern handover point. Each carried bundle disappears from the visitor pile and appears aboard, one at a time. Switch Tab during loading; the same resident and cargo remain.
4. Press Space during sailing/loading, F5, resume and later F9. Verify the earlier boat position and carried/aboard wool return paused. Resume to see departure only after aboard = 4, followed by exported = 4. Repeat U and verify no new goods or voyage.

Two shipping tests cover the wait/full-load/idempotence rules and the full real shearing/barter/fish/food/export chain with solo and two-resident crews, traversable paths, actual carrier/boat cargo projection, pause during both sailing legs, and persistent mesh entities. Existing save-continuation tests now include the voyage, and the legacy-save test verifies the default voyage for older snapshots. Input guards include native U activation, both camera modes and focus/mouse-release suppression.

## Boat crew and sail handling

The collection boat now carries **two visible visiting sailors** throughout its arrival, loading and departure. One stands by a steering oar; both are permanent children of the boat and travel with it. They are distinct from the founder/coastal helper and do not add household members, consume household rations, recruit ashore or take logistics jobs. Their tunics, bodies and rigging are original procedural geometry.

A curved, two-sided square sail is fully deployed offshore, lowers during the **last three seconds of arrival**, stays furled during loading, then opens during the **first three seconds of departure**. The small furled cloth shrinks as the hanging sail opens, attached to the same yard. The pose is derived directly from the saved voyage phase and elapsed simulation time; it cannot flutter on a separate wall clock while paused or restart its animation after F9. Existing version-1 saves need no new fields. The same boat, crew, sail and cargo entities remain in both camera modes and hide together when the voyage ends.

This is a visual crew/rigging pass. Route and 20-second sailing durations remain scripted; wind, sail force, animated sailor work, turning maneuvers and independent crew needs are future work. Three-second sail handling and the two-person crew are illustrative choices, not historical measurements or a reconstructed Gotlandic rig/crew complement.

To check: use C/J/U (optionally N), follow arrival until the sail lowers, and watch it open after all four bundles are loaded. Press Space and F5/F9 midway through raising/lowering: the cloth should retain its exact height. Tab shows the same two sailors and cargo from the shore. One additional ECS test verifies sail poses across both sailing legs, docking and completion, serialized voyage restoration, pause/camera independence, two persistent visiting crew entities parented to the boat, and unchanged household worker count/material state.

## Live settlement inspection and compact overview

The initial overview now shows the camera mode, year/season, world time, resident count, owned food, shared timber and selected tree, plus the latest order feedback. **F2** expands/collapses the original detailed counters. The inspector on the right shows one selected subject; **I** cycles **home → founder → helper (if present) → boat → closed**, then back to home. These two display controls work while the window is focused in either camera mode, including released first-person mouse capture. They do not pause the simulation or issue economic orders.

In strategy, click a resident, the house or a visible boat to inspect it. Selection uses conservative bounding footprints and the nearest eligible object; an intervening tree retains tree selection. Hidden/completed boats cannot be picked from the scene, but their manifest is still available with I or the **Boat** inspector button. Native **Home / R1 / R2 / Boat / Close** buttons navigate/close the inspector in strategy; R2 is dim and ignored until the helper exists. Keyboard digits 1–3 still select trees. First-person mouse capture keeps its navigation behavior; I provides inspection without a competing click action.

- **Resident:** actual role/home, readable current job, the specific item currently carried (including raw versus salted fish and seed batch), and the resident holding the coastal job.
- **Home:** only its own pantry grain/fish and firewood, food/fuel consumption and missed-demand counters, ration timing (or waiting for first delivery) and winter fuel status. Visiting sailors are not counted as household residents.
- **Boat:** current voyage phase, visiting sailors aboard/off scene, and each of the four original wool bundles' current location, with stored/used salt counts. The list updates during actual loading and export; it grants no materials.

Inspection remains available during Space pause and follows the same world across Tab/F9. It retains a resident's domain ID rather than a transient scene entity. Loading a solo save while inspecting the helper returns the inspector to the home. UI selection and F2 layout are local display choices and are not stored in the save file. Inspector and native-button clicks cannot fall through to tree picking. This is a read-only small-scene inspector, with approximate selection footprints rather than arbitrary mesh-depth selection, camera following, contextual orders or a new economy system.

Manual check:

1. Start fresh: verify the compact overview and Home panel, with one resident and no delivered food/fuel. Use I through founder/boat/closed/home; absent helper is skipped. Toggle F2 twice and verify counters/current orders remain unchanged.
2. Click the founder or house in strategy; use native Boat/Home/R1 buttons and Close. Click a tree and order F as before. Click inside the panel and verify the selected tree does not change. R2 becomes available after N.
3. During fishing/salting/barter/loading, inspect the actual carrier and boat. Verify the described item and each wool slot agree with the visible cargo. Tab keeps the same selection and I changes it in first person; normal click-to-recapture still works.
4. Pause and use I/F2: the world stays paused. Load a solo save while R2 is inspected; verify the panel falls back to Home without an orphaned resident. Lose window focus and verify inspection keys/buttons are ignored and do not replay on refocus.

Three new tests cover nearest subject/tree occlusion and hidden-boat picking; focus, native buttons, panel-click claims, closed-panel behavior, camera modes, helper disappearance and no mutation of paused simulation state; and owned-home/cargo/manifest descriptions from actual model slots. Existing material, save, crew, sail and input tests remain in the full suite.

## Sculpted coastal graphics pass

The most visible box primitives have been replaced by original authored mesh generators: a continuous curved wooden boat with inside/outside shell, shaped deck, rounded gunwales and swept stems; shaped tunics, rounded limbs/boots, belts, hands, hair and simple faces for residents/visitor/sailors; rounded timber wall courses, doorway frame, a bowed thatch surface with strand/color variation, uneven eave fringe and ridge; and irregular clustered foliage. Shared furniture/rack/plank meshes now have softened timber edges. Matte cloth, wood and foliage materials reduce the former plastic shine. Vertex colors give roof, hull, deck and foliage local variation without external textures.

The same existing residents, cargo slots, boat, sail handling, save data, authored routes and collision footprints drive these new models. Geometry does not grant stock or change work speed, food demand or boat capacity. F9 loads older version-1 sessions and immediately shows their current work/cargo with the new art. First-person and strategy inspect the same simulation entities. Roof overhangs and foliage are visual, not new collision walls; movement retains the existing clearances.

Both quality levels use the new main silhouettes. High uses 70 eave tufts per side and five bough clusters per pine layer; Low uses 35 and three, respectively, alongside the existing grass/shadow settings. Meshes/materials are shared where practical, including the eave tufts, boughs and softened furniture cube. Finite meshes use unit normals and consistent triangle winding; the new geometry test also checks that the roof and deck face upward. Linux software rendering verifies functionality at both settings; macOS/Metal performance requires desktop testing after this increase in scene detail.

There are no external models, image assets, textures or new dependencies. This remains a stylized painterly prototype, with further landscape/animation/material work possible. Horizontal log courses, roof fibers, hull lines, clothing/hair and tree shapes are artistic interpretations, not verified reconstructions of a particular Gotlandic building, vessel, costume or botanical survey circa 900 CE. See `docs/visual-references.md` for the evidence/interpretation boundary.

To compare, load an existing boat/loading save and inspect the house and boat in strategy, then Tab to view the sailors and hull from the shore. Follow an actual delivery: the item must remain with the same resident. Test C/J/U and Space/F5/F9 as before. Captures in `docs/screenshots/sculpt-*.png` include matched Low views and High close-ups.

## Resident motion

The founder and invited coastal helper now swing opposite legs and arms while walking, use task-specific arm motions for felling, field work, shearing, fishing and salting, and hold their arms towards their actual carried timber, grain, wool, salt, fish or seed batch. The axe is a child of the right arm and hides while carrying goods. Cargo continues to use the same material slots and world positions; animation cannot create or deliver resources.

`src/motion.rs` computes poses from the resident's current task, cargo, heading and saved `SimulationClock`, with shoulder/hip pivots authored in `art.rs`. `presentation.rs` applies those poses to the existing resident entities. Space freezes all resident motion, Tab observes the same pose in either view, and F9 restores the saved clock and heading. Heading now comes from fixed-step simulation displacement rather than render-frame differences. Version-1 saves accept an optional `facing` field; older saves default to zero until their next movement. Visiting sailors keep their existing poses.

These are simple procedural limb swings and bounded arm reaches, without elbow/knee joints, terrain foot placement or full inverse kinematics. Work gestures and gait timing are artistic interpretations. No new assets or dependencies are required. Three additional tests cover opposite leg swings, cargo-directed arms, old saves, and exact resident pose/heading restoration across pause and camera changes.

To test: order a tree with **1**, **F**, follow the worker through walking, felling and log delivery, then try **C**, **J** or **P/L** for other work/cargo poses. Invite the helper with **N** to watch simultaneous work. Pause mid-delivery, press **F5**, resume, then **F9**: the same job, cargo, body direction and limb pose should return paused. Check both views with **Tab**.

## Coastal art study: textured surfaces and one skinned resident

This review slice establishes an editable asset workflow beyond the earlier primitive-based models. The founder now uses a Blender-authored glTF skin with project-authored clothing/rig and a CC0 MakeHuman anatomical head: a 15-joint skeleton with weighted clothing, elbow/knee/ankle articulation, an adult silhouette, facial landmarks, cuffs/neckline/seams, boots, belt and pouch. `resident.rs` replaces the founder's old render parts only when the complete embedded model is ready, reattaches the existing axe to the hand, and poses the rig from the same saved worker/task/cargo/heading/clock. The founder's simulation entity, job and material inventory persist. Helper and sailors retain their previous art for this first model study.

`coast.rs` replaces the stacked flat shore discs and uniform boulder necklace with a continuous tessellated meadow/gravel/submerged shelf, broken angular limestone beds and clustered stones. The playable centre stays level; this is not a new height-aware navigation system. Soil, limestone and timber use original tileable base-color, normal and roughness maps. Vertex colors add broad meadow variation and visual path wear. Grass uses curved tapered blades with local color variation; pine sprays leave gaps between needles, with tapered trunks and visible bough supports. High/Low retain their shadow difference and use up to 450/160 grass patches before placement exclusions. Texture detail and the new character currently share one resolution/LOD across tiers.

All runtime art is embedded in the binary, so launching the built executable does not require copying a separate assets folder. No new Rust dependency is needed. Editable `.blend`, deterministic texture generation, export scripts and an independent validator for glTF geometry, normals, joint indices and weights live under `tools/art/`; see [asset provenance and regeneration](assets/README.md).

**This remains a quality study, not finished production graphics.** The environment is still a compact diorama with a level playable centre. Roof/water/props and the remaining people need further art work. The new skin has procedural bone poses rather than polished animation clips, facial animation, finger articulation, full cargo IK or foot planting. The costume and appearance are artistic interpretations. Evaluate the captures and desktop build before extending this model to everyone.

Test the default High setting and `--quality low`: inspect the shore and founder at walking distance with Tab, order **1/F** and follow felling/log delivery, pause with Space, save with F5, resume and load with F9. Check heading, knees/arms, cargo and the axe after load and camera changes. Existing material flow/inspection/save controls remain the same. Graphical Linux software-Vulkan checks establish rendering functionality, not Apple Metal performance.

## Continuous coastal landscape renderer

The reference-driven renderer pass replaces the isolated island with a **120 × 108 m coast and hinterland**: shared height-field terrain/navigation, independently culled terrain chunks, hills blending into a gravel beach, deterministic woodland/shrubs, dry stone boundaries and limestone stacks. First-person height follows the terrain and strategy panning reaches the new surroundings. Existing worker routes, household/material stocks, landing and boat water level retain their clearing coordinates.

An embedded forward-PBR water shader adds animated wave normals, shallow/deep color, a foam fringe and sky Fresnel shading above the actual seabed. Surface mip chains use linear-light color averaging, normalized normals and anisotropic filtering. Static gravel/wall/grass groups and shared crown variants limit per-object overhead. High adds HDR/TAA/SSAO; Low uses simpler camera effects and lower terrain/vegetation density. The home has timber framing, muted infill, stone footing and weathered thatch. The authored skin now also replaces helper, visitor and sailor bodies; each actual resident animates from their own saved work state. Visitors keep standing poses.

**F4 toggles the HUD** for visual review. It changes UI visibility only; Space/F5/F9, Tab and the economy remain available. The initial strategy angle places the coast on the right. These changes build the rendering foundation towards the supplied image; distinct character/costume art, polished animation, roof/prop detail and further material/composition work remain. See [renderer architecture, limits and desktop test sequence](docs/rendering-target.md).

## Current resident renderer: textured anatomy and native clips

The runtime people now use MIT-licensed Rocketbox facial/hand anatomy and skin
textures with project-authored clothing, an 80-joint skeleton and four native
Bevy animation clips. Each worker blends from its own saved task/clock; contact
IK corrects stance feet and reaches for actual cargo. Space and F5/F9 preserve
paused and mid-transition poses. Visiting people breathe without gaining worker
roles. Older saves load; new version-one payloads add optional animation state.

This supersedes the earlier 15-joint/procedural resident descriptions above.
It is an art/animation replacement, not a completed landscape overhaul, full
skin SSS or new behavior/navigation AI. All people still share one face. See
[provenance, architecture, limitations and authoring steps](docs/textured-residents.md).

Run with `cargo run --release --locked -- --quality high` (the `--` before game
options is required). Tab enters first person; Space pauses; F4 hides the HUD.

The resident proportion correction shortens the exposed neck by 4 cm while
preserving facial shape, eyes/hair alignment and the neck/collar connection.
A slightly fuller tunic waist softens the pinched torso silhouette. See the
[matched asset portraits and limits](docs/textured-residents.md#proportion-correction).

The wrist correction continues the anatomical hands into the sleeves with
weighted forearm skin, removing the visible gap at each cuff. Export validation
checks both connections through the animation clips and crossfades; see the
[before/after portraits](docs/textured-residents.md#connected-hands-and-sleeves).

## Repeat coastal work and annual trade

The first coastal batch still uses the existing orders: **C** shear, **J** barter,
**P** fish, **L** preserve, **H** supply home and **U** collect the paid wool.
After that batch, **U** can authorize another complete coastal round instead of
leaving the coast permanently exhausted. The boat panel explains what blocks it.

A later round requires a later gameplay year, spring/summer, a full gameplay
year of fleece regrowth after each sheep's shearing, a completed shipment, all
four fish eaten at this home, both salt pouches consumed, all four wool bundles
exported, and no outstanding coastal worker delivery. It never deletes existing
stock to make room. Until all conditions hold, pressing U changes no inventory.

Once accepted, U queues shearing, fishing, barter, salting and wool collection for
the next batch. Home food supply keeps its existing standing order. New fish
start uncaught, salt starts with the visitor, and wool starts on the sheep; the
same actual workers must perform and carry every step. Coat size gradually
regrows with world time. The same visual entities are reused for the next batch.
The boat panel counts completed voyages across rounds, and fish meal and salting
counters remain cumulative. Nothing repeats without U authorizing the next round.

Regrowth pauses with Space, persists through Tab/F5/F9 and is independent of
T/Y sunlight. Older saves default the new counters safely; pre-feature shorn
sheep have no recorded growth delay. The next accepted round records the current
year, so loading a late save does not grant missed years' worth of cargo.
These yields, regrowth timing and a spring/summer trade window are gameplay
choices, not archaeological claims. This adds repeat coastal work. The following second-farmstead slice extends
that foundation to two households and up to three residents.

To test: complete the first real C/J/P/L/H/U chain, wait for fleece growth and a
later spring/summer, then press U. Follow the next round in either view, save
while wool is carried and reload. Expect four additional fish meals, two salting
batches and one additional completed voyage after the work finishes. The three-
round simulation regression checks twelve actual fish meals and six batches.

## Specialties on the shore path

New visiting families arrive with a specialty for each adult, drawn from 30
skills. The same offer appears in the HUD in either camera and in the second
farmstead's inspector. **I** shows an adult's own specialty before and after **G**;
children do not arrive with a trade. A new playthrough chooses a fresh seed;
saving and loading preserves that seed and each family already on the path.
Older residents keep their previous records without newly assigned specialties.

For now, the lead worker's timber framing speeds up assembly after both logs
are delivered; grain growing speeds up sowing and reaping, not crop growth.
Other specialties are biographies until their jobs are available. No specialty
places resources in a pantry, changes ownership, or starts an unavailable job.
Press **Backspace** when shown to decline a first offer. The family walks back
along the path without taking any timber, and another family can visit the
same empty plot later. They have separate identities and specialties. Each
authored plot currently has one alternative family; you may leave it empty,
but cannot keep asking for new draws.

These are game specialties, not an inventory of thirty formal Viking Age
occupations. One person could perform many sorts of work. The
[Historiska museet farm overview](https://historiska.se/utforska-historien/kunskapsbank/den-vikingatida-garden-i-myt-och-verklighet/)
discusses spinning, weaving and smithing; the
[Fröjel excavations](https://www.gotland-fieldschool.com/research/fr%C3%B6jel.html)
document metal, bone and antler craft at a Gotlandic harbour, not every village.

### A fish-preserving specialist at work

With **F8** enabled, the existing **L** salting order can hand off a batch to
a settled adult with the fish-preserving specialty. The coastal worker delivers
the usual two fresh fish and one traded salt pouch and can move on to other
work. The specialist walks to the table and visibly works the batch. The crew
then carries the two original preserved fish back to storage. The specialist
earns a dated deed for completing it, not for volunteering or walking. A family
without the skill keeps the original workflow. Turning F8 off does not abandon
a handed-off batch and older in-progress salting remains with the same worker.
The curing time and ingredient ratios are game abstractions, not instructions
for preserving actual food.

## Local standing at the shore booth

After the first real wool-for-salt exchange, press **F6** to contribute a
shared shelf to the booth. The founder's household needs three portions in
its pantry and one spare log beyond known building and winter reserves.
The founder finishes the current assignment first, then checks the available
surplus, carries the real log and works at the booth. It is not possible
to finish the shelf without giving up a log and some of the founder's time.
The installed shelf is visible in both views; the **I** card records a
dated deed and separate standing at that particular booth. This is one
local recognition, not a title of rank or a historical claim about trade law.
Prices, shipments and merchant stock are unchanged; old saves have no shelf
or standing until the work is actually done.

With the shelf finished, **F8** enabled and the coastal helper (**N**) present,
Hegbjarn leaves the next paid salt pouch on the shelf instead of carrying it
home himself. Austain finishes any current task, walks to the booth and
carries that same pouch to storage. Only the actual carrier receives the
delivery deed. Old salt jobs are never diverted; without the shelf or helper
the founder still carries his payment as before. Disabling F8 after the pouch
was set aside does not strand it. Neither price nor supply changes.

### Resident command bar

Click a resident in strategy view. In first person, aim at a resident and
click to inspect them and release the mouse for the bar. The bar replaces the
general shortcut panel while a resident is selected; Close or an inspector
shortcut returns to the general controls. It shows name, age, known family,
household wellbeing, specialty, and current work. Households still run their
usual routines; commands use their existing resource, role, and queue rules.
Hjorulf can be asked to collect one egg or take a handful of hen feed to the
yard. Feed is a small yard chore, not a crop stock or an egg production boost.
Existing keyboard shortcuts still work.
Eilikn's **Milk a cow** and Sven's **Go hunting** each queue one additional
trip for that person, even with household routines off. They finish any
current trip first. Milking waits for a ready cow and pantry space; hunting
waits out winter and requires room on the game shelf. A hunt can still fail.
A settled Fish Preserving specialist has **Preserve one batch** in their bar.
The order waits for two stored raw fish, one stored salt pouch and the shared
table. The coastal worker brings those ingredients; only the named specialist
processes them. It works with routines off and does not start the standing
salting order or interrupt an earlier batch.
Open a farmstead's card to click its named residents; the resident bar has a
back link to their home. H3–H10 in the inspector jump directly to established
outlying farmsteads. In first person you can also aim at a farmstead and click
to open its card without moving the resident or the simulation.
A settled outlying household's grower with an established field can **Sow own
field** from their resident bar. This queues one sowing from that home's own
seed, even with routines off. It waits for the grower and the planting season.
If the season closes in transit, the grower returns the seed and retries next
spring. A deed is recorded only when the ordered sowing is finished.
**Shear** (or **C**) stops continuing woodland felling when there is shearing
to do. The worker finishes the current delivery; loose wood left in the forest
waits until after the sheep. An established outlying farm's lead resident can
also **Bring food** or **Bring firewood** without F8. One trip waits for room
and real shared surplus without consuming reserved seed or building timber.
Selecting a different supply replaces the waiting trip, not cargo already moving.
**Harvest own field** queues one existing crop for its grower, even with F8
off. The grower waits until the crop is ripe, harvests it, and carries each
sack home, saving the first for seed and the rest for the local pantry.
Both adults on an established outlying farm can take a supply trip. Select
the adult by name; the selected person goes, not their partner. A household
handles one trip at a time. The selected adult's bar shows the waiting supply
order and its current reason, such as a stocked pantry or no shared surplus.
Once that villager is fetching it, the trip is shown only as current work.
The grower's bar shows queued field work separately from current activity:
sowing waits for planting season; harvesting waits for ripe grain, which
stops growing in winter. The queue is still visible after loading a save.

## Individual farmstead woodwork

Houses 1–5 keep their established timber-and-thatch framing and footprints,
but have individual wall/roof finishes, lintel reliefs and doorway joinery.
The motifs (chevrons, diamonds, bars, crossed braces and herringbone) are
original visual interpretations, not attested emblems or statements about
household status. They appear only when the house is complete and stay tied
to its site in both views and existing saves. Doors and routes do not change.

The [Gotland county archaeological overview](https://www.lansstyrelsen.se/download/18.59f9b38b19a7678e62718eb4/1763132833512/Kunskapsammansta%CC%88llning%20TLG.pdf#page=79)
is comparative background for timber building traditions, not evidence for
these exact façade details.

## Visible produce and supplies

The original field and the established outlying plots use original cereal
meshes: low green growth becomes tall, bristled golden ears before harvest.
Only existing ripe crops and harvested stock are rendered, with no change to
growth, routes or quantities. Grain and seed move as tied cloth sacks; wool
has a folded, tied-fleece shape. Salt uses a smaller pouch; the catch has a
forked tail, fins and gill detail. The same meshes follow actual items as
they are carried, stored, traded or loaded aboard in both views.

## Named specialist workplaces

Select any settled migrant adult in the resident bar. **Build boat** queues their own coastal worksite and a small clinker-inspired open hull, even if no family has the Boatbuilding specialty. Boatbuilders assemble it faster; other adults keep their own specialty and can still build their own specialist workshop. A resident with **Brewing** can select **Build brew house & brew** to queue a smaller timber shelter with a thatched roof. If the same resident has both jobs, they complete one physical task before starting the other. The chosen resident finishes their present field or supply trip, carries two actual timber units from the shared stores (only spare timber above building and fuel orders), assembles their worksite in stages, and returns home. Adults can work in separate workshops; visitors and children cannot assert these jobs. A finished hull waits on its trestles until assigned to an established migrant adult. Select **Fish with built boat / pause** in that resident's bar (the crew member need not be the boatbuilder or have a Fishing specialty). The resident waits for their current delivery or field work, pulls the same completed hull down to a separate coastal landing, rows it offshore, brings a real fish home and repeats once the household has eaten that catch. The new landing is part of the finished boat project, not the original pier. An occupied boat cannot be assigned twice; pausing or selecting a different resident chore finishes the current trip and cargo, and a paused empty boat can be reassigned to another settled adult. The hull, landing, named crew, actual catch and ration use survive saving and both camera views. The original four trade fish and separate first-home fresh catch retain their own slots; additional fish are not salting or export stock. This is an abstract game economy, not a reconstruction of actual Gotland fishing grounds or catch sizes.

The brewer automatically returns when at least two own local grain sacks and committed seed are present; one real sack travels from their pantry to the brew house and becomes one modeled ale batch, leaving a food sack and seed. No actual brewing recipe or instant inventory. After the first real batch, choose **Brew repeat / pause** to let that specialist keep filling their existing brew house, up to three distinct kegs. With F8 on, the household gathers real surplus grain when brewing needs it; a seed sack and at least one food sack are retained at each pickup. Pausing or choosing another chore finishes the current physical load before stopping; the full store stops automatically when deliveries are disabled, or waits for a free vessel when they are enabled. Each visible keg retains its original grain slot and harvest generation. Select **Deliver ale / pause** to let that named adult physically collect a finished keg and bring it to the household, one at a time. A separate fictional adult household occasion uses the delivered batch after 48 simulation seconds, frees its reusable vessel slot and allows another real batch; it does not feed children or replace food or water. Enable both repeat and delivery for a continuous cycle, or pause either independently; another chore pauses both future orders while an underway load finishes. Ale trading is a later stage. The names, assigned jobs, worksite, timber IDs, carried grain and first product persist in either view and across old-save loading. Costs, times, shelter placement and goods are gameplay abstractions, not exact historic reconstructions.

### More named woodland outings
In a settled migrant household, select either adult and choose **Go hunting / pause** in the resident bar. This starts repeat outings for that person, regardless of specialty, with the original fictional time-and-catch model. The Hunting specialty shortens recovery between outings. They wait for winter to end, a free worker and space for their own catch. Other adults may go out concurrently to separate destinations. A successful outing creates one physical wrapped food bundle, which the named worker carries to their own pantry and the household eats on its usual ration clock; unsuccessful trips create nothing. Click the same action again or select another chore to stop future outings without dropping an underway load. The original Sven's one-outing menu and routine remain unchanged. No new animal species, realistic hunting method or combat mechanics are implied.

### Named woodland work

Select any settled migrant adult and choose **Cut timber / pause**. The first
available named woodcutter travels to a reachable mature tree, visibly works
at the trunk, then carries both actual cut logs to the shared stockpile one
at a time. Woodcutting specialists cut faster. The separate tree reservation
coexists with the original founder/helper's woodland order and respects the
same timber-space and live-log limits; the second log is reserved for its
cutter until delivery. More than one migrant may be queued, but one migrant
woodland batch is active at a time. A standing order continues until no room
or reachable trees remain. Pause or choose another chore to finish the
current batch and return before changing work. Tree, actor, route and log
identities persist across saves and both camera modes.

### One shared smithy

When the third farmstead is completed and inhabited, select an existing worker (Hegbjarn, Austain or Rodvisl) or a settled
adult in the newer households and choose **Build shared smithy**. One shared
workplace is allowed; the builder brings two spare physical logs, assembles
the visible shelter and returns home. Then select either the builder or
another eligible adult and choose **Work shared smithy**. Each
abstract metal import is exchanged at the shore booth for one actual spare
timber unit. It has a separate material ledger and does not use or replace
any of the old four wool payments, two salt offers or fish. The named worker
carries that imported parcel to the smithy, completes a timed fictional job
and carries one physical tool tray to the shared store. Iron smithing
specialists complete the work faster; the random roll is not an access gate.
The existing founding workers finish the current trip and cargo before
leaving for the smithy, using their same persistent resident and position;
while queued without materials they may continue ordinary work. Children
and visiting families cannot take these adult jobs. Each finished tray stays
in the shared store, identified by its own actual timber payment. Choose
**Work shared smithy** again for one more batch, or **Smithy repeat / pause**
to continue automatically while spare timber and capacity permit. Pausing
or assigning a different chore finishes a batch already underway; queued
repeat work can be cancelled before its next payment. The resident card
shows the three-tray store limit; each tray is visibly stored, with no free
new output or implicit consumption. Choose **Collect tools** on an eligible adult to collect one existing tray
from the shared store. The named resident finishes their current trip, walks
to the store, physically carries the tray back, and receives one permanent
personal toolkit only when the trip ends. Collection and production take turns
at this shared workplace; collection frees precisely one store slot on pickup.
The same real trade-payment ID remains accounted for, and the same resident
cannot collect another kit. Once equipped, their existing woodland-felling
phase is 25% shorter (in addition to any Woodcutting specialty), with
unchanged timber yield and capacity. The card displays their equipment;
this is a fictional gameplay benefit, not a reconstruction. This original workshop is inspired by the documented, slightly
later [Klints workshop](https://www.gotland-fieldschool.com/fieldschool/excavation2027/)'s compact shelter and working surface, not an exact
reconstruction or a real-world metalworking process; the trade price and
work times are game abstractions.

### Hens at the newer farmsteads

A settled migrant adult can choose **Acquire hens** from the resident bar.
The new hen yard needs a clear place near the farmstead, outside existing
houses, crop plots and other work sites. The adult finishes their current
trip, brings one real surplus timber payment to the shore booth, then carries
the household's pair of hens home in a small slatted transport basket.
The new household's birds walk, pause to peck and lay eggs in their own
nests. Their child can choose **Collect egg** or **Feed hens**; when household
routines are enabled, egg collection also continues automatically while
their pantry has room. The same physical egg moves from nest to basket/hand
to the household's own pantry, then is eaten on its ordinary ration clock.
Each farmstead owns and tracks its own pair and egg slots. The founding hens,
their pantry, the shared sheep and all coastal trade goods retain their
existing behavior. The timber exchange and productive cycles are fictional
game balance, not a reconstruction of actual prices or husbandry practices.

Settled adults on the migrant farmsteads can also choose **Acquire sheep**.
A named adult fetches one real surplus timber payment, pays at the shore
booth, and leads two sheep to a separate, clear pasture by their own farm.
The paid flock travels and grazes between patches, stopping to feed; its
pasture can coexist with a hen yard. The household card shows its own sheep
and separate wool stock. **Shear own sheep** assigns either settled adult;
they wait until free, approach each sheep, clip it, collect the four physical
fleece bundles and deliver them one at a time to the household wool platform.
These first four bundles are finite local stock; further craft/trade use
and renewed production are future stages. The founding trade flock, four
trade wool IDs and existing loose craft wool remain separate. Older saves
have no new animal yard or paid stock until a player orders it.

The shared smithy unlocks a separate **Forge weapons** order once eight
**inhabited residential farmsteads** are finished (not sheds, decorative
structures, visitors or an incomplete eighth farmhouse). The resident card
reports the threshold, then a separate four-crate weapon-equipment store.
Choose an available adult; each order uses one real spare timber payment in
the village's fictional barter economy, a generic timed workshop duty, and
physical delivery of a sealed game-equipment crate to the shared store.
The original tool store, issued toolkits, and the coastal salt/wool/fish
ledger are unchanged, even if the tool store is full. The order can be
cancelled before it starts; a paid batch finishes before another job.
This is deliberately abstract game inventory, not a reconstruction of weapon
manufacture, weapon statistics or combat. Equipment issue and expeditions
are later gameplay stages. Older saves retain their actual goods without
receiving free equipment.

### Village well and household water

A shared limestone well with timber windlass stands north-east of the first longhouse. Click it in strategy or first person to inspect drawn water, trips and the waiting queue. With **F8** household routines enabled, established migrant farmstead partners fetch water on their own when there is room in their own two-bucket store. Each named woman walks with an empty wooden vessel to her distinct waiting place, waits for the shared well, fills it and brings the same vessel home. Select a partner in her resident menu and choose **Fetch water** to request a trip even with routines off; current jobs and filled buckets finish before switching. Children and visiting families cannot place this order. Eilikn at the first household also fetches water, even before a second home is occupied. She leaves through the longhouse doorway; milking and water use mutually exclusive work locks, and a manual Milk a cow or Fetch water order changes only waiting work, never a filled vessel in transit. Cows continue grazing and replenishing milk while she is away. Ragnhild at the second farmstead also fetches water automatically or by explicit order once her family has settled. Her own yard route pauses while she is away; the children continue their usual games, and a swaddled infant stays with her while she carries the bucket in her other hand.

Each filled bucket is a separate reusable vessel. A household consumes one stored bucket every 38 simulation seconds after its first delivery; shortages are recorded separately and do not yet change the food ration or health model. This is a fictional division of everyday chores and an abstract water economy, not a reconstruction of historical gender roles or the exact well at Fröjel. Older saves have no recorded past water deliveries or missed water. The optional new ledger starts on actual trips, resumes a carried bucket across save/load and both cameras, and does not change older food, tool, timber or livestock stocks. New route searches avoid the well; the camera can leave its footprint if standing there in an older view. Reference for artistic interpretation: [Fröjel excavations](https://www.gotland-fieldschool.com/research/fr%C3%B6jel.html).

### More household cows

Select either adult in a settled migrant household and choose **Acquire cow**. The actor reserves an unobstructed pasture, uses one real spare timber payment at the shore booth, and leads a cow back to that yard. Each owned cow walks between feeding patches, pauses to graze and lowers its head. With **F8** household routines enabled, the available farmstead partner automatically milks the ready cow; select **Milk own cow** to order either adult manually. The same vessel goes from the actor to the cow and then to the household's separate shelf. Two milk portions can be stored, consumed by the existing household ration clock, and replenished only by a real new trip. Existing founding cows, their milker, and the original food/trade stocks are separate. Old saves load without retroactive cows or dairy history. Cattle at Fröjel/Ridanäs are documented in [the faunal study](https://www.gotland-fieldschool.com/GwenBakke.pdf); the individual farm placement, numbers, timing and animal appearance are artistic/gameplay choices.

**Acquire pig** is available for either settled migrant adult, independently of owning a cow, hens or sheep. The named adult pays one real unreserved timber log at the shore booth and physically leads one pig to a distinct reserved yard. Pigs root at several patches, walk slowly between them and rest; rooting leaves small visible soil patches. They forage without player orders (even with F8 off). This first pig stage has no free food output, breeding or meat production. Pigs contribute no dairy stock. Pig remains are also documented in the Fröjel/Ridanäs study; the modeled animal and husbandry layout are interpretations, not a reconstruction of a specific excavated pen.

**Acquire goat** reserves an independent browsing yard for a settled farm, pays one real surplus timber log, and leads a distinct goat home. Goats walk, stop to browse at different heights, and move between irregular feeding patches even with F8 off. **Milk own goat** sends either named adult to collect a real milk vessel; with F8 on the available farmstead partner also milks automatically. The goat's two vessels and shelf are separate from the cow and water; both animals feed the same household ration clock without creating a second ration. Existing cows, pigs and other animals remain independent. The goats are plausible artistic/gameplay livestock: the Fröjel/Ridanäs faunal study identifies unresolved sheep/goat material, not proof of goats at this particular settlement.

**Group visit to Lind.** With eight completed homes, click Lind farm (F10 is only a camera shortcut), choose **Group visit**, select two to four named settled adults across the pages, then **Start visit**. Click a selected name to deselect it. A draft can be cancelled from the farm card; a queued visit can be cancelled until the first participant leaves. Adults finish their current work, each walks to the meeting point, waits for the others, then follows the actual shared trail with separate positions. They spend time at Lind and physically return to their own starting places; no other chore uses the same person while away. The household and independent farm continue their own clocks. The farm card shows the chosen people and ongoing visit. A completed round trip records each visitor's dated deed once. This is a peaceful visit, not an automatic donation, tax, armed expedition or source of free goods. Existing individual food gifts remain unchanged. Save/load and both views observe the same journey; speeding up the observer does not speed up the residents.

**Acquire geese** lets either named settled migrant adult reserve a separate yard, pay one actual surplus timber log at the shore booth, and lead a pair of white/grey domestic geese home. Both birds physically settle before acquisition is credited; their distinct feeding circuits, walking, pecking and neck/foot movements continue with F8 off. Existing hens/nests, sheep, cows, pigs, goats, wells and distant journeys remain separate. This stage supplies living birds, not eggs/meat yet; the goose design is a plausible artistic interpretation, not a reconstruction of a documented Fröjel flock.

**Request tax** on Lind's farm card unlocks with eight occupied homes, alongside the separate peaceful group visit and food gift. Choose 2–4 named settled adults and start the tax visit. They finish current work, gather and physically walk to Lind. The independent family may refuse: it must have an established friendship (a completed peaceful visit or received gift) and at least two own pantry sacks when the selected first adult reaches the grain rack. No seed or last food sack is taken. One actual grain sack is removed from Lind's crop ledger only at that pickup, visibly carried back, and enters the selected adult's home pantry once the entire group returns. It feeds the existing household ration clock; another tax request waits until that sack is eaten. Refusal transfers nothing and the group returns peacefully. The farm card shows the relationship and last decision, and the household's dated history records actual successful delivery. This is a fictional relationship/economy mechanic, not a reconstruction of Gotlandic taxation or a conflict mechanic.

**Collect equipment** lets a named adult claim one completed, separately paid abstract equipment crate after eight occupied homes. They finish current work, physically walk to the shared equipment store, collect the existing crate and return to their previous location. The same unique paid crate identity is carried and then issued once to that person, recorded separately from toolkits. A different chore cancels an unstarted collection without removing the crate; already collected cargo still returns. Issued sets free storage room for further genuinely paid crates. The resident card shows issued equipment; no combat or real weapon types/mechanics are introduced in this stage.

**Raid Lind (fictional permanent consequence).** After eight occupied homes, once at least two eligible settled adults have collected actual personal game equipment, Lind's card offers **Raid Lind**. Choose two to four equipped adults, then **Confirm raid** (the menu warns of permanent loss). Back to Lind → Cancel visit discards the selection or an unstarted trip. A confirmed group finishes its work, gathers, and walks the same real inland route; refusing tax never starts a raid. The first implemented conflict is an abstract narrative outcome, without combat controls or weapon simulation: only after the group reaches Lind does the saved event record Torsten's death and the destruction of the house. Sigrid and Yrsa survive but are displaced; after the smoke clears they pace the yard slowly. A brief stylized glow and smoke give way to a lasting damaged house, independent grain and gifts become inaccessible, and the farm no longer produces or consumes food. Its prior crop, gift and tax ledgers remain as history; no loot or new goods are credited. The group walks home and receives a dated history entry, not a reward or rank. F10, camera switching and save/load all observe the same aftermath. The site remains inspectable, including the lost resident's record, but new visits are disabled until a future recovery system exists. This is a fictional consequence, not a historical reconstruction.

### Farmsteads with individual belongings

The ten player farmsteads have their own permanent sidewall frame rhythms,
pegged braces and uneven limestone edging, with a tucked-in resting ledge and
a different hanging object beside the door (woven tray, cloth, rope, paddle or
wooden utensils). These handcrafted, muted material details complement the
existing individualized door motifs and thatch roofs. Fitted upright planks
close each gable beneath the reeds, with visible timber seams rather than a
flat dark triangle. The profiles are
deterministic per established home, not inferred from a family member's
specialty or rank. Only completed homes show these belongings; they are
decorative rather than additional stores, goods or orders. The existing
building collision, routes, resource meshes, and save data are unchanged.
This is period-inspired original art, not an archaeological reconstruction.

### Alva: a second independent inland farm

**F11** shows Alva farm in strategy or visits its safe first-person observer
viewpoint, about 286 m from the founding home and 79 m away from Lind.
Press the same shortcut again to return to the exact previous camera pose;
F10 still visits Lind. Switching directly between F10 and F11 retains the
original return pose. Arrows retain their existing acceleration in empty
inland corridors and slow near both farmyards. A winding western spur
branches from the old track before Lind; map extent and the 180 saved forestry
IDs stay the same. The two farmsteads have distinct architecture and names;
Alva is an original period-inspired fictional location, not a reconstruction.

Click Alva or its residents Arvid, Ragna and Disa. Arvid actually carries
his own seed and harvested sacks; the family has distinct crop cycles,
stored grain and meal clock, and no player ownership or manual chores.
With F8 off they continue working. Old saves are unchanged while paused;
Alva initializes when simulation resumes. Existing Lind gifts, tax, group
journeys and the persistent ruined-house history are untouched. This
stage adds Alva as a separate inspectable living household. After eight
occupied homes, click Alva → **Donate food** → choose a named settled adult
→ **Donate food to Alva**. The adult takes one actual own grain sack while
leaving one at home, walks the longer western branch at the same physical
speed, and returns after delivering it to Alva's separate gift shelf.
Alva consumes the sack on its own ration clock. F8 gathers actual surplus;
only one gift or group journey may be active at once. F11 is camera-only.
Even after Lind is ruined, Alva remains a separate living recipient.
Click **Group visit** at Alva, choose two to four named settled adults,
then **Start visit**. They gather, walk the longer spur together, spend time
at the farm and walk home. A completed visit establishes a friendly
relationship only with Alva and records each visitor's dated deed;
no free goods change hands. Existing Lind visits and gifts are untouched.
Alva can still receive peaceful visits if Lind has been destroyed.
Choose **Request tax** at Alva to ask for a surplus grain sack after
establishing friendly relations. The farm may refuse; the first selected
adult collects the real sack only if Alva has at least two own sacks at pickup.
The same shared tax-food allowance and household ration apply to both farms,
but their source ledgers and diplomatic history are independent. Lind's
existing agreements and aftermath are unchanged.

### Wool preparation
The separate loose craft-wool batch already collected by a settled Weaving
specialist can now be worked with **Prepare wool** in that resident's card.
The weaver finishes any current trip, picks up their family's actual wool,
carries it to a small wooden workbench, prepares the fibres and returns to
the yard. The prepared fibre remains a single owned batch at the bench;
it does not yet become yarn or cloth. Choosing another chore cancels only
a queued preparation; once work starts, the physical batch is completed
before leaving. The four coastal wool trade rolls are unchanged. Older
saves without a preparation order retain their original stock. This
workbench and combs are plausible game art, not a reconstruction of a
particular Gotlandic find.

### Spinning
Once the family's named Weaving specialist has prepared the actual loose
craft-wool batch, select **Spin wool** on the same resident. They collect the
prepared fibres from their workbench, carry them a short way to a clear
working spot, and spin with a visible hand spindle. After completing the
work they carry the resulting skein back to the bench. There is only one
physical batch: the prepared fibres become yarn, not an additional stock
item. Queued work can be replaced; an active job completes its real cargo.
The old four trade rolls and older raw/prepared saves are unchanged. This
is a small fictional craft simulation with a plausible spindle and whorl;
it is not a reconstruction of a particular Gotland find.

### Weaving
After the same household's Weaving specialist has delivered a skein of yarn,
select **Weave cloth** on that resident. They fetch the actual skein, carry
it to a small upright warp-weighted loom, weave a single modest piece of
cloth, and carry the finished folded fabric back to the bench. The visible
growing cloth is the same craft batch, not a second inventory item. A queued
order may be replaced; an active job completes its physical cargo. Older
raw, prepared and spun saves retain their exact material and deeds, and the
four coastal trade rolls are unchanged. The frame and clay weights are
original game art inspired by archaeological examples of upright looms,
not a reconstruction of any specific find. Renewable craft wool and further
cloth uses remain future stages.

### Village soundscape
The village now has quiet original environmental sound effects, not music or
spoken dialogue. Waves fade with distance from the coast, wind stays gentle,
and occasional bird-like calls come from different coastal and woodland
locations during the day. Animal-like calls use the actual present hens,
sheep, cows, pigs, goats and geese, and woodwork, smithy strikes and rowing
splashes only come from actual active workers. The strategy view listens near
its ground focus; first person listens from the walking position. Spatial
cues fade with distance, and changing the test speed does not pitch-shift or
multiply them. The world stops making work/animal sounds while paused; the
air and sea are quieter. Press **F12** (or Fn-F12 if required by the Mac's
keyboard settings) to silence or restore all sound. The HUD shows ON/OFF.
All sounds are generated in memory by the game's own Rust code, without
recordings, new dependencies or external audio licenses. Audio is
presentation-only and does not change saves; it is disabled for benchmarks.
