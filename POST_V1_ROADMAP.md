# Crime Syndicate — Post-v1.0.0 Roadmap

> **Note**: `v1.0.0` is strictly **feature-frozen** for stability, polish, and playtest verification. All concepts below are planned for **`v1.1.0+`** after `v1.0.0` ships cleanly.

---

## 1. K9 & Exotic Pets Specialist (Proposed by `deidarazika`)

### Phase A — K9 Handler Specialist & Tactical Dogs
- **Unlock & Recruitment**: Recruit a dedicated K9 Handler specialist who trains and deploys Syndicate attack/tracker dogs.
- **Tactical Follower Dogs**:
  - Follow the Boss on foot (and ride/deploy alongside crew).
  - **Hostile Scent / Radar Marking**: Automatically mark nearby armed enemies, hidden ambushes, or gang defenders with red objective blips.
  - **Combat & Dispatch Assist**: Boosts Gang Base Raid & Convoy Hit odds when assigned to a dispatched squad, and actively tackles/engages hostiles in player-led fights.

### Phase B — Exotic Animal Trafficking & Predator Heists
- High-risk underground smuggling & exotic predator heists (stealing rare Florida panthers, Bengal tigers, or legendary alligators from private Leonida estates/collectors for black-market buyers or guarding your own HQ/safehouse grounds!).

### Verified Native GTA VI `1.0.2.1` Animal Models (from `appearance_menu/src/npcs.rs`)
All models below exist natively in GTA VI `1.0.2.1` and can be spawned cleanly via VIper's standard `Model::from_hash(...)`:

| Category | Model Name | Hash (`u64`) | Notes |
|---|---|---|---|
| **K9 Dog** | `crm_dog_shepherdgerman_m_00` | `0x1CFE14F55D98CE23` | German Shepherd (classic tactical K9) |
| **K9 Dog** | `crm_dog_rottweiler_m_00` | `0x3CD15BC7AE86F886` | Rottweiler (male) |
| **K9 Dog** | `crm_dog_rottweiler_f_00` | `0x3B7318464FD78059` | Rottweiler (female) |
| **K9 Dog** | `crm_dog_pinscherdoberman_m_00` | `0x72FA12A8666EFEF6` | Doberman Pinscher (male) |
| **K9 Dog** | `crm_dog_pinscherdoberman_f_00` | `0x0D218D6D1BC9A48E` | Doberman Pinscher (female) |
| **K9 Dog** | `crm_dog_terrierbullpitamerican_f_00` | `0x21C22A21438D2714` | American Pit Bull Terrier |
| **Big Cat** | `crm_panther_florida_m_00` | `0x26417F50D0746FE7` | Florida Panther |
| **Big Cat** | `crm_panther_black_m_00` | `0xC6E7E49266B1EE9F` | Black Panther |
| **Big Cat** | `crm_panther_legendary_m_00` | `0xE33C86AE4646CB4E` | Legendary Panther |
| **Big Cat** | `crm_tiger_bengal_m_00` | `0xE7F7F58DC54686D9` | Bengal Tiger |
| **Big Cat** | `crm_bobcat_florida_m_00` | `0xFC68E808B510F820` | Florida Bobcat |
| **Reptile** | `crr_alligator_american_m_01` | `0x2BAC3FDB15AB81A9` | American Alligator |
| **Reptile** | `crr_alligator_legendary_m_00` | `0x3B07B997653A57C7` | Legendary Alligator |
| **Reptile** | `crr_alligator_twohead_m_00` | `0x16CE78044EED2B21` | Two-Headed Alligator (rare exotic heist!) |
| **Reptile** | `crr_snake_pythonburmese_m_00` | `0xF5D268E5D381D898` | Burmese Python |
| **Predator** | `crm_bear_blackamerican_m_00` | `0x77DC3510037DCE9B` | American Black Bear |
| **Predator** | `crm_bear_legendary_m_00` | `0x0A96439A006436D6` | Legendary Bear |

---

## 2. Billionaire Finale Op (Hooked from Operation Debt Ceiling)
- Follow-up operation after Operation Debt Ceiling's billionaire hit-squad ambushes: track down the tech billionaire's private compound for a high-stakes kidnap or elimination finale.

---

## 3. Racketeering Ops (Proposed by `deidarazika`)
- **Protection Rackets on Local Businesses**:
  - Dispatched-only autonomous operations with **lower risk and lower manpower requirements** than full raids/heists.
  - Generates steady recurring dirty cash from pressured Leonida storefronts.
  - Nudges the player's GTA VI Criminal Profile gradually toward **Psycho** (clamped safely below Irredeemable).
  - Supported by a **dedicated new Squad + Manager** slot specifically for racketeering operations.

---

## 4. Two-Way Personal Garage <-> Gang Garage Vehicle Transfer (Proposed by `deidarazika`)
- Transfer owned/tuned personal cars directly into the **Gang Garage** and transfer Gang Garage cars back into your **Personal Garage** (excluding planes & boats).
- Lets players bring custom-tuned personal builds into Gang Garage deliveries or summon Syndicate specialty rides (like the Race Car) via Scooter Bros / personal garage workflows.
