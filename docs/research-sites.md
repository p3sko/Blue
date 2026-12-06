# Blue research: competitors, data sources, advice (2026-12-06)

Legend: [V] = verified live today by me (HTTP call or code read); [S] = secondary source, often a rival vendor's blog (biased); [?] = unverified.

## A. Competitors
| App | Features | RAM / complaints |
|---|---|---|
| Blitz | Auto builds/runes, matchup builds, scouting, CS/gold trackers, jungle/minimap timers, post-game death analysis. Standalone Electron (hexgate.pages.dev/blog/hexgate-vs-blitz-vs-mobalytics/) | ~800-1000 MB, leak in long sessions; heavy ads (side panels ~1/4 screen), Trustpilot 2.3/5 [S] https://www.itero.gg/articles/what-is-the-best-league-of-legends-companion-app-in-2025 ; premium from $3.99/mo [S] hexgate link |
| Porofessor (Overwolf) | Lobby scouting (best-in-class), 5 draft picks, next-item overlay, gold/CS | ~1000 MB; 404/error screens; Streamer Mode disables scouting [S] itero link |
| Mobalytics app (Overwolf) | GPI score, cheat sheet, matchup guide, power-spike alerts, jungle timers, post-game ranking, paywalled VOD | ~1400 MB, spikes ~2000 MB, freezes, many ads [S] itero link; Plus $9.99/mo [S] hexgate link |
| U.GG | Build site + desktop auto-import; now under Mobalytics umbrella [?] (mobalytics.gg/ugg returned 403) | no data |
| OP.GG desktop | Match history, scouting, jungle timers (not Herald/Baron), jungle path, inhibitor timers, healing-item tracker, control-ward count, voice "AI agent" https://op.gg/desktop/en/games/lol | Called heavy/laggy only in OP.GG-adjacent marketing [S]; no measured figures |
| Facecheck, DeepLoL, iTero | Facecheck (Overwolf): lane-opponent build/aggression, runes import https://overwolf.com/app/convex_apps-facecheck ; DeepLoL: AI advisor, paid pro https://pro.deeplol.gg ; iTero: standalone Electron ~650 MB, enemy-aware items, AI draft/macro coach, one small ad [S] itero link (author affiliated) | |
| Lolalytics, League of Graphs, Probuildstats, METAsrc | Websites only; I found no feature details for Probuildstats/METAsrc [?] | |
| Overwolf platform | Official guidance: 8 GB min, 16 GB recommended https://support.overwolf.com/support/solutions/articles/9000184425-performance-issues-fps-cpu-memory | Users report >2 GB total https://ideas.overwolf.com/ideas/OWPLAT-I-901 |

RAM figures are anecdotal; no independent benchmark exists. **Blue's lightness claim must be measured by us** (Task Manager, in-game).

### What Riot forced / forbids
- Feb 2025: Riot product lead says Blitz/Porofessor overlays are legal, but tracking **enemy ultimate cooldowns** crosses the line (info not in client); only "extrapolating information we already provide" is OK https://www.pcgamesn.com/league-of-legends/lol-blitz-plugins . Apps reportedly removed enemy ult timers around Mar 2025 [S] https://lazyelo.com/are-lol-apps-safe ; Riot's own page lists "global ult alerts" as forbidden field-of-intelligence alteration https://support.riotgames.com/en-us/riot/events/third-party-applications
- Jungle timers are NOT banned [S lazyelo]; Riot's dev policy: no ads inside Riot properties (game, loading screen, client); free tier required; products must be registered https://developer.riotgames.com/policies/general
- **Game-memory access blocked by default from 6 Oct 2026** for unknown apps; known apps get a grace period until April 2027, then must use official APIs https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps . Not a ban by itself. Implication: Blue must use only LCU + Live Client Data API (127.0.0.1:2999) + Riot API, never memory/screen-reading.
- Blitz "ban" in Feb 2025 was NetEase/Marvel Rivals, not League (pcgamesn link).

## B. Data sources (all tested 2026-12-06 from curl, no auth)
| Source | Pattern | Fields | Rank filter | Notes |
|---|---|---|---|---|
| **OP.GG champion API** [V] | `https://lol-api-champion.op.gg/api/KR/champions/ranked/{champ}/{role}?tier=emerald_plus` ; list: `/api/global/champions/ranked?tier=...` | core_items, boots, starter_items, summoner_spells, runes/rune_pages, skills, skill_masteries, counters (champion_id, play, win), game_lengths, trends | yes (`tier`) | 200, JSON, `Access-Control-Allow-Origin:*`, no limit header seen. Undocumented; used by draftly for the HTML side only. Closest to what the site frontend calls |
| **U.GG stats2** [V] | `https://stats2.u.gg/lol/1.5/overview/{patch 16_23}/ranked_solo_5x5/{championId}/1.5.0.json`; `.../matchups/...` (3.2 MB, 200); version map `https://static.bigbrain.gg/assets/lol/riot_patch_update/prod/ugg/ugg-api-versions.json` | Positional arrays: `[region][rank][role] -> [[runes],[spells],[starters],[core],[skills],[late items],[totals],...]`; matchups similar | yes, numeric keys (10 = Emerald+, per LaneSense) | Static S3 files (cheap). `ap_overview` 403. Layout may change, layout documented only by code: https://github.com/YasiSaps/LaneSense (BuildProvider.swift) |
| **Lolalytics mega** [V] | `https://a1.lolalytics.com/mega/?ep=build-full&p=d&v=1&patch=7&tier=emerald_plus&queue=420&region=all&c=ahri&lane=middle`; `ep=list`, `ep=counter` | build-full: runes, spells, startSet, skillOrder, skill6/10/15, item1..item5, boots, popularItem, winningItem, enemy (by lane, wr/delta/n), counters; vs-matchup variant exists | yes (`tier`, `patch`=days or patch, `lane`, `vslane`) | `ax.` host now 404, use `a1.`. Needs UA; `ep=counter` returned 404 for my guess [?]. See https://github.com/angelotc/draftly (src/data/lolalytics.rs) |
| Mobalytics GraphQL | `https://mobalytics.gg/api/lol/graphql/v1/query` answers (422 "no operation provided") [V] | schema not documented; only a widget doc https://mobalytics.gg/?p=34645 | ? | Skip: fragile, needs query reverse-engineering |
| METAsrc | no JSON found [?] | | | skip |
| **Data Dragon** | `https://ddragon.leagueoflegends.com/cdn/16.23.1/data/fr_FR/item.json` [V] | items, champs, runes, spells, icons, i18n | n/a | Official, free https://developer.riotgames.com/docs/lol |
| CommunityDragon / Meraki | `raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/...` [V], `cdn.merakianalytics.com/riot/lol/resources/latest/en-US/champions/Ahri.json` [V] | richer champion/ability/item stats (item passives, heal/anti-heal tags in stats) | n/a | Good for local item-tag logic (anti-heal, armor, MR) |
| Riot Match-v5 API | developer.riotgames.com | raw matches | build your own | Only fully legal route; personal key rate-limited (limits not on the page I fetched [?]) |

Legality: none of U.GG/Lolalytics/OP.GG offers a public API. robots.txt on u.gg and lolalytics.com allows `*` but declares `ai-train=no, use=reference` (content signals) [V]. I could not read their ToS (403/404) [?]. Reuse is a grey zone: acceptable for a private friends tool with caching (24 h TTL), never redistribute/resell; any of them can break or block at any time. Riot says products "should use supported services from Riot Games for data ingestion" (policy link above).

### Open-source consumers (stars/date via GitHub API, 2026-12-06)
- LeagueAkari/LeagueAkari, 4917 stars, MIT, active (2026-12-06): LCU toolkit https://github.com/LeagueAkari/LeagueAkari
- dustinblackman/Championify, 867 stars, MIT, last push 2023-11 (dead; item-set import via LCU files) https://github.com/dustinblackman/Championify
- angelotc/draftly, 9 stars, 2026-12-01: Rust, Lolalytics mega + OP.GG + LCU + DDragon, draft recs https://github.com/angelotc/draftly
- YasiSaps/LaneSense, 1 star, 2026-10: u.gg stats2 + LCU + Live Client overlay (macOS) https://github.com/YasiSaps/LaneSense
- ATypescriptEnjoyer/Sigil, 6 stars, 2022: u.gg rune/spell importer via LCU https://github.com/ATypescriptEnjoyer/Sigil
- xPerSki/lolalytics-api, 4 stars, 2025-07: HTML scraper (avoid) https://github.com/xPerSki/lolalytics-api
Search for "LeagueAutoRunes"/"ugg api" returned nothing relevant.

## C. Recommended legal, free approach for friends-only Blue
1. **Static**: Data Dragon (names, icons, item data, i18n FR) + CommunityDragon/Meraki for item stat tags.
2. **Builds/runes/spells/skills/starters per champ+role+tier+patch**: U.GG stats2 JSON as primary (static files, rank keys), OP.GG champion API as fallback, Lolalytics a1 mega as second fallback. Cache per patch, fetch only the champion at hand (one request each lock-in), ship adapters behind one interface so a break is a one-file fix.
3. **Matchup winrates / counters / counter-of-counter**: U.GG `matchups` (or OP.GG `counters`, Lolalytics `enemy` by lane + vs endpoint). "Counter of counter" = for each of the top-N counters of the enemy, look up winrate vs that enemy and pick the best with n above threshold (Lolalytics `enemy` list has n; use shrinkage toward 50% for small n).
4. **Situational items**: nobody documents the algorithm [?]. Blitz-like "matchup builds" can come from Lolalytics vs-endpoint builds [V endpoint exists, per Lolalytics URLs]; the rest must be our own rules over live enemy data: enemy comp from LCU (champ select) and Live Client `playeritems` (visible enemy items). Rules: heal/shield tags (from Meraki/CDragon champion data) -> Executioner's Calling/Oblivion Orb family; AD share > 65% -> armor; AP share > 65% -> MR; suppression/hard CC list (hand-curated) -> QSS/Mercurial; many tanks -> %HP/pen. Use build data's `winningItem`/`popularItem` as candidate pool so suggestions stay in-role.
5. Stay compliant: no memory reads, no enemy ult timers, no hidden info; Live Client API only.

## D. High-value, low-noise advice (general coaching practice, not from a single source; [?] on numbers)
Hard numbers found: CS/min ~6-7 solid for Iron-Gold, 7 viable through Plat, 8 solid / 9-10 excellent for laners, jungle 5.5 ~Plat, >6.5 Diamond; no authoritative per-rank table exists (sources conflict) https://www.highgroundgaming.com/good-cs-per-minute-lol/ , https://agatasmurf.com/lol-cs-calculator/ . Best fix: compute our own benchmarks from Match-v5 sampled by tier.
- All ranks: back when gold >= next core component (e.g. ~1300 first back, 3000+ for a completed item) and about to be at low HP/mana; ward after back; "wave state + objective spawn" reminders (dragon/grubs/herald 30-60 s before spawn, from Live Client event data); show the gold lead as a number.
- Iron-Silver: 3-4 messages max: CS goal, ward trinket, don't fight at 0 vision, buy control ward, group for objective.
- Gold-Plat: power-spike alerts (first item, level 6, 2 items), enemy item completed (from `playeritems`), tempo of jungler (scouting from lobby).
- Emerald+: matchup specifics (trading patterns, summoner cooldown, recall timing), itemization pivots vs enemy comp, objective trade priorities; keep overlays quiet, user already knows basics.
- Per role: top = wave/TP timing, jungle = camp timers and pathing, mid = roam windows when wave pushed, ADC = CS + spike items, support = ward/control-ward count and roam windows.
- Noise rule: max one alert at a time, silent by default, per-rank profile, no ads.
