# Blitz.gg for League of Legends: feature inventory (checked 2026-12-06, patch 26.23)

Confidence: [V] = read directly on blitz.gg this session; [R] = third-party review (competitor-biased); [?] = unverified.
Blitz support/help articles and blitz.gg/pro are login-gated or return 403, so per-feature detail (exact numbers shown) is limited to the one-line descriptions below.

## Official feature list (https://blitz.gg/lol and https://blitz.gg/lol/overlays) [V]
Labelled "App/Web Feature" or "In-Game Overlay". Descriptions are Blitz's own words, paraphrased.

### App / web features
- Auto Import Runes & Builds: imports best runes and builds "for every situation". Fires when you hover or lock a champion in champ select; Blitz pops up to ask Build preferences and Overlay settings (https://support.blitz.gg/hc/en-us/articles/8771266395535). Review claim: imports runes, summoner spells, items, skill order, no Overwolf needed [R] https://buildzcrank.com/en/blog/mobalytics-vs-blitz-vs-porofessor/
- Suggested Picks & Bans: power picks, synergies, counters.
- Profile & Match History: all stats and previous matches. Detail (LP graph, filters) NOT confirmed.
- Post-Match Analysis: "key insights". Detail NOT confirmed; reviewers call it "Basic" [R].
- Tier Lists: every mode (see below).
- Pro Builds: see pro builds and import them into the game. Home page shows live pro games per patch (player, region, KDA, time ago).

### In-game overlays
- Loading Screen Scouting: insights on allies, enemies, champion matchups. Per-player data fields NOT documented publicly [?].
- Minimap Timers: jungle camps, inhibitors, dragon respawn.
- Ultimate Timers Overlay: teammate ult cooldown shown on portraits (allies only; enemy ult tracking is the line Riot objected to, see below).
- Benchmarking Overlay: key performance metrics in real time (metrics not named).
- Item Value Difference Overlay: compare value of players' item inventories.
- Recommended Skill Order: which skill to level, following the selected Blitz build.
- Jungle Pathing Overlay: best camp-clearing route.
- Trinket Reminder Overlay: highlights the trinket when it is ready to use.
- ARAM Mayhem Augments Overlay: Blitz's hand-made ARAM Mayhem augment tier list shown while picking.
- ARAM Health Timers Overlay: health relic respawn timers in ARAM.
- Arena Augments Overlay: Arena augment stats while picking.

Not listed by Blitz (so NOT offered, as far as the site shows): gold-diff graph overlay, ward reminders, recall timing, CS-per-minute overlay as a named item (probably inside Benchmarking), enemy ult/summoner timers, AI coach.

## Game modes and pages (nav links, https://blitz.gg/lol/champions/overview) [V]
- Champions pages: Ranked Stats, Mastery Stats, ARAM Stats, URF Stats, Arena Stats, Arena 3v3 (Trios) Stats, Synergies.
- Ranked meta table columns: rank, role, champion, tier, win rate, patch WR change, ban rate, pick rate, lane WR, matches. Default filter Emerald+ (Solo/Duo toggle on tier list).
- Tier lists: /lol/tierlist/{classic, aram, aram-mayhem, urf, arena, arena-trios}.
- League Classic data: champions, items, masteries, runes pages (/lol/league-classic/...).
- Dedicated ARAM Mayhem augments page, Arena augments page (/lol/aram-mayhem-augments, /lol/arena-augments).
- Champion build guides (editorial), articles, patch notes, news, "New Dawn" (League Next) hub.
- "Import Builds" button on tier list: classic builds, runes, masteries, items imported into the client.

## Free vs Premium (https://blitz.gg/premium) [V]
- Premium: $4.99/month, or from $3.33/month billed annually.
- Premium table lists only: Ad-free experience; LoL "Masters+ Builds"; "OTP Builds (In-Game)".
- Everything else on the feature list appears free (ads in app and overlay). Reviewer says free covers rune import, build suggestions, basic overlays [R]. Competitor page implies some overlays are gated but gives no list; Blitz's own table gates none beyond the above.

## AI coach
- None found. Blitz has no AI feature in its LoL toolset per reviewers [R] https://buildzcrank.com/en/blog/best-league-of-legends-app-2026/

## Riot constraints / removals
- Riot product lead said Blitz in LoL incurs no penalties; also agreed tracking enemy ult cooldowns crosses a line (Riot does not want apps giving info beyond restating data Riot provides). https://www.pcgamesn.com/league-of-legends/lol-blitz-plugins
- A low-quality page claims enemy ult timers had to be removed by 2025-03-13 [?, no Riot source].
- Riot memory-access policy: from 2026-10-06 unknown third-party apps blocked from reading game memory; approved apps get a grace period to April 2027, after which they must use official APIs or remove features. https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps
  Implication for a clone: use only the Riot Live Client Data API (localhost:2999), LCU, and Riot public APIs; no memory reading.

## Reviewer assessment (competitor sources, biased) [R]
Strong at champ-select automation; overlay "thinner" than Mobalytics/Porofessor (no ward heatmaps); scouting "Limited"; post-game "Basic"; builds static, not adapted to gold/enemy team. https://counterplays.com/blog/best-lol-overlays
