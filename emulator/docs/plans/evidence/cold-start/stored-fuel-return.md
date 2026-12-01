# Where the cold-start excess goes, and whether it comes back in time (research, 2026-12-01)

Written for the B4 follow-up in `exit-cold-stall.md` §6.4 to §6.6 (branch merged from
`worktree-agent-a5f1f3f4a7aea60cc`, head 1ab9802d). Nothing in the plant, the engine files or the
tests was changed. Two read-only `cold_start_log` runs were made (§4); their logs are in
`stored-fuel-return/`.

Labels: **FACT** (read in the named source, or from a run), **INFERENCE** (reasoned, with the
evidence and what would confirm it), **UNKNOWN**, **REPORTED** (seen only in a search summary).
"Abstract" means only the abstract was read. Graph readings are mine.

## 1. Result in brief

- **No source read gives a rate at which the stored excess returns to the charge in the first
  seconds of a cold start, at any temperature.** The one cycle-resolved return figure is Sampson and
  Heywood's (SAE 950678, abstract): "about 10%" of the initially unaccounted over-fuelling shows up
  later "as burned fuel or as hydrocarbon emissions". It is at room temperature, gives no time
  scale and no split between burned and HC, and the full text could not be reached.
- **The one measured return with a time scale is a slow one, and it does not burn.** Shayler,
  Davies and Scarisbrick (SAE 971656, abstract): on a 1.8 L PFI I-4 down to −5 °C, stored fuel
  peaks at about 0.75 g a cylinder, about 1 g returns over 100 s, and "Fuel stored is poorly mixed
  on return to the bulk mixture and passes into the exhaust system primarily as unburned
  hydrocarbons." Fuel lost past the piston is about 2 g over 200 to 300 s.
- **Ma himself puts the return outside his window.** The stored portion "will eventually appear
  in the output measurement, but not in the time window of interest" (p. 49), which is 20 cycles
  (Fig. 2.11). A9L's sync gap falls in the fifth or sixth engine cycle after its first injection (§4),
  inside that window.
- **Arithmetic (INFERENCE):** at Shayler's mean rate (10 mg/s a cylinder) a port gets about 2 to
  2.5 mg between two of its charges at A9L's gap speeds. The gap charges need 0.2 to 4.8 mg more
  to cross the plant's lean limit (λ 1.6) and about 5 to 9 mg more to burn at λ 1.3. Even if all
  of it burned, Shayler's return does not reliably bridge the gap, and his abstract says it mostly
  does not burn.
- **Recommendation: do not build a return.** No source gives one that acts on the sync gap's time
  scale, and the source the plant's term comes from says it does not act there. The A9L stall at
  −7 and −20 °C stays a blocker. §6 lists the measurements that would settle it.

## 2. Sources

### 2.1 Sources read

| ID | Source | What was read |
|---|---|---|
| S-MA05 | Qi Ma, *Model based control and efficient calibration for crank-to-run transition in SI engines*, PhD, Ohio State, 2005. https://etd.ohiolink.edu/acprod/odb_etd/ws/send_file/send?accession=osu1125429289&disposition=attachment | Full text, re-read for this question: pp. 18-19, 48-50 (Fig. 2.11), p. 132, references [37], [38], [40] |
| S-SDS97 | P. J. Shayler, M. T. Davies, A. Scarisbrick, *Audit of fuel utilisation during the warm-up of SI engines*, SAE 971656, 1997. https://saemobilus.sae.org/papers/audit-fuel-utilisation-warm-si-engines-971656 | Abstract (the page's `citation_abstract`, read in full) |
| S-SBS99 | P. J. Shayler, C. Belton, A. Scarisbrick, *Emissions and fuel utilisation after cold starting spark ignition engines*, SAE 1999-01-0220. https://saemobilus.sae.org/papers/emissions-fuel-utilisation-cold-starting-spark-ignition-engines-1999-01-0220 | Abstract |
| S-SB99J | P. J. Shayler, C. Belton, *In-cylinder fuel behaviour and exhaust emissions during the cold operation of a spark ignition engine*, Proc. IMechE D 213 (1999) 161-174, doi 10.1243/0954407991526775 | Abstract (Crossref) |
| S-SH95 | M. J. Sampson, J. B. Heywood, *Analysis of fuel behavior in the spark-ignition engine start-up process*, SAE 950678, 1995. https://saemobilus.sae.org/content/950678 | Abstract |
| S-DAR97 | N. J. Darnton, PhD, Nottingham, 1997 (as `film-sources.md`). https://repository.nottingham.ac.uk/server/api/core/bitstreams/d3679b27-dffb-4a58-813a-f13123580fed/content | Full text, re-read: pp. 25, 34, 37, 41-42, 53-55 |
| S-TAK09 | Y. Takahashi, Y. Nakase, Y. Katou, M. Tomimatsu, *Quantitative analysis of intake port and cylinder wall-wet during cold start of port fuel injection engine*, Rev. Automot. Eng. 30 (2009) 355-361. https://www.jstage.jst.go.jp/article/jsaereview/30/4/30_4_355/_article/-char/en | Abstract (full text restricted) |
| S-TAK09T | Takahashi, Katou, Tomimatsu, Nakase, *Analysis of cylinder wet distribution during cold start of a port fuel injection engine*, Trans. JSAE 40(4) (2009) 1017-1022. https://www.jstage.jst.go.jp/article/jsaeronbun/40/4/40_4_1017/_pdf | Full text (Japanese, scanned): pp. 1017, 1018 (Tables 1-2, Fig. 3), 1022 (conclusions) |
| S-TAK06 | Takahashi, Nakase, Ichinose, SAE 2006-01-1051 | Abstract |
| S-CAMB | Cambustion application note, *"Injector Interrupt" intake fuel puddle evaluation*, PFI 1.8 L. https://www.cambustion.com/files/1606395901-fuel-puddle.pdf | Full (one page, one figure) |
| S-FOX92 | Fox, Min, Cheng, Heywood, SAE 922170 | Abstract |
| S-SHIN94 | Shin, Cheng, Heywood, SAE 941872 | Abstract |
| S-SHIN95 | Shin, Min, Cheng, SAE 952481 | Abstract |
| S-SC02 | Santoso, Cheng, SAE 2002-01-2805 | Abstract |
| S-LC04 | Lang, Cheng, SAE 2004-01-3057 | Abstract |
| S-CAS00 | Castaing, Cowart, Cheng, SAE 2000-01-2836 | Abstract |
| S-KC02 | Klein, Cheng, SAE 2002-01-2804 | Abstract |
| S-LHC01 | Landsberg, Heywood, Cheng, SAE 2001-01-3587 | Abstract |
| S-COW04 | Cowart, SAE 2004-01-1915 | Abstract |
| S-CH08 | Cowart, Hamilton, SAE 2008-01-1309 | Abstract |
| S-HEN95 | Henein, Tagomori, Yassine, Asmus, Thomas, Hartman, SAE 952402 | Abstract |
| S-LH98 | Luan, Henein, SAE 982645 | Abstract |
| S-STAN99 | Stanglmaier, Li, Matthews, SAE 1999-01-0502 | Abstract |
| S-STAN97 | Stanglmaier, Hall, Matthews, SAE 970043 | Abstract |
| S-WG97 | Witze, Green, SAE 970866 | Abstract |
| S-BSZ02 | Bruno, Santavicca, Zello, SAE 2002-01-2751 | Abstract |
| S-SC95 | Schurov, Collings, SAE 952485 | Abstract |
| S-CUR96 | Curtis, Aquino, Trumpy, Davis, SAE 961186 | Abstract |
| S-HEN93 | Hendricks, Vesterholm, Kaidantzis, Rasmussen, Jensen, SAE 930767 | Abstract |
| S-STS95 | Shayler, Teo, Scarisbrick, SAE 950067 | Abstract |
| S-QM99 | Quader, Majkowski, SAE 1999-01-1107 | Abstract |
| S-QUE98 | K. B. Queenan, *Observation and measurement of fuel distribution within a spark-ignition engine*, PhD, UCL, 1998. https://discovery.ucl.ac.uk/id/eprint/10102252/1/Observation_and_measurement_of.pdf | Full text searched; no return or storage figures |

Also seen and set aside: Meyer and Heywood SAE 970865 and 1999-01-0563, Luan and Henein 2002-01-2802
and 2006-01-1052, Aquino 810494, Hires and Overington 810495, Fozo and Aquino 880691 (abstracts; no
storage or return figures). Three par.nsf.gov papers (SAE 2020-01-0312, 2021-01-0536, a 2022
parametric study) are GDI and out of scope.

### 2.2 Not read (failed to load)

| Document | Host | How it failed |
|---|---|---|
| Sampson, MIT S.M. thesis 1994 (handle 1721.1/34083), the full text behind S-SH95 | dspace.mit.edu | Web firewall, HTTP 429, on the page, the bitstream and the REST API (`/server/api/pid/find`) |
| Cuseo, MIT S.M. thesis 2005 (1721.1/32380): residual fuel from each cycle into the next | dspace.mit.edu; core.ac.uk/download/78069504.pdf | HTTP 429; HTTP 403 |
| Lang, Santoso, Castaing MIT theses | dspace.mit.edu | HTTP 429 |
| Full texts of SAE 971656, 1999-01-0220, 950678, 952402, 982645, 2008-01-1309, 930767 | saemobilus.sae.org | Paywalled (abstract pages load) |
| Shayler and Belton, Proc. IMechE D 213 | journals.sagepub.com | HTTP 403 (previous pass); abstract via Crossref |
| Henein and Tagomori, *Cold-start hydrocarbon emissions in port-injected gasoline engines*, Prog. Energy Combust. Sci. 25 (1999) 563-593 | sciencedirect.com; Semantic Scholar | HTTP 403; abstract elided by the publisher |
| Takahashi et al. 2009 RAE full text | jstage.jst.go.jp | "Journal restricted access" (the `_pdf` link returns an HTML page) |
| core.ac.uk mirrors 4404628, 78063255 | core.ac.uk | HTTP 403 |
| Ioannou, UCL PhD 2000; UCL mixture-preparation thesis 10098443 | discovery-pp.ucl.ac.uk | HTTP 403 |
| SAE 961117 | saemobilus.sae.org/content/961117 | The page carries no title or abstract. The lead's SAE 2000-01-1946 is a carbon-carbon piston paper (Seabrook et al.), not a Shayler fuel-transport paper; the intended number is UNKNOWN |
| "Kim and Cheng" first-cycle fuel accounting | – | No paper of that authorship on this topic found |

## 3. Figures

### 3.1 How much of the cold-start fuel goes unburned, and how it splits

| Figure | Source | Engine, temperature | Label |
|---|---|---|---|
| −15 °C start: RINJ summed over 20 cycles 4729 mg, MBFM 800 mg (17 % burned) | S-MA05 p. 48, Fig. 2.11 | I-4 PFI, −15 °C | FACT |
| The loss "persists all the time when the engine is not fully warmed up", even when rpm almost reaches steady state | S-MA05 pp. 48-49 | same | FACT |
| "the largest portion ... is stored temporally in engine subsystems, while the rest escaped through the exhaust" | S-MA05 p. 49 | same | FACT (stated as belief; no split given) |
| First cycle: 64 % port wall-wet, 24 % cylinder wall-wet, 12 % burned | S-TAK09 abstract | 2.362 L I-4 (S-TAK09T Table 1; same rig is INFERENCE); temperature not given in the abstract | FACT (abstract) |
| Start-up: about 5 × stoichiometric fuel in the first one or two cycles; "nearly ten injections at stoichiometric idle" remain unaccounted after ten cycles | S-SH95 abstract | two production vehicles, room temperature | FACT (abstract) |
| Warm start: over-fuelling 130 %, unaccounted after ten cycles about one idle injection | S-SH95 abstract | same, hot | FACT (abstract) |
| Unaccounted fuel at a −15 °C start: 33-45 % at t = 0, about 10 % at 100 s, about 1 % at 400 s | S-DAR97 Fig. 4.3(b) (`film-sources.md` §3a) | Ford 2.0 L DOHC 8V, EEC-IV strategy | FACT (graph) |
| Of the UEGO-unaccounted fuel, extra exhaust HC is about 33 % (DOHC) and about 50 % (Zetec) | S-DAR97 pp. 53-55 | DOHC and 1.8 L Zetec | FACT |
| Post-combustion UHC 40-80 % of pre-combustion UHC; 12-25 % of it reaches the exhaust unoxidised | S-CH08 abstract | CFR single cylinder | FACT (abstract) |
| Liquid fuel entering the cylinder gives 3 to 7 times the HC per unit mass of vapour fuel | S-LHC01 abstract | warm, pre-vaporised base fuel | FACT (abstract) |

### 3.2 The stores

| Store | Figure | Source | Label |
|---|---|---|---|
| Port film, fast | Accumulation mostly within 3 engine cycles of cranking | S-CH08 abstract | FACT (abstract) |
| Port film, fast | Port fuel reaches the cylinder on the 3rd cycle after starting; port film thickness grows over 6 cycles | S-TAK06 abstract | FACT (abstract) |
| Port film, motored purge | After injector and spark are cut, port-film HC at exhaust port 1 decays with T63 about 1.3 s at ECT 20 °C and about 1.0 s at 80 °C (my reading: 20 °C peak 21 500 ppm C3, floor about 4 300, 63 % down at about 1.75 s from the cut at 0.35 s) | S-CAMB figure | FACT (graph); speed and load not stated (UNKNOWN) |
| Valve film | Low-volatility fuel on the valve grows for 5 to 15 cycles, then "slowly" declines | S-BSZ02 abstract | FACT (abstract); no rate |
| Cylinder wall | 24 % of first-cycle fuel (above); at −7 °C, closed-valve injection, about 40 % of the observed wall area is wet by cycle 4; colder ambient, larger area | S-TAK09; S-TAK09T p. 1022 conclusions (2)-(3) | FACT (S-TAK09T full text, Japanese, my reading) |
| Cylinder wall | Wall fuel has "low vaporization rates"; its HC insensitive to coolant temperature | S-STAN99 abstract | FACT (abstract) |
| Cylinder wall | Open-valve injection wall fuel "did not completely vaporize over the engine cycle and built up over successive motored cycles" (250 rpm) | S-STAN97 abstract | FACT (abstract) |
| Cylinder wall | In-cylinder films "last for several minutes after engine start-up" | S-DAR97 p. 41 | FACT (secondary) |
| Cylinder, next cycle | "Some of the liquid fuel survives combustion into the next cycle"; fuel injected in one cycle influences delivery in later cycles | S-SHIN94, S-SHIN95 abstracts | FACT (abstract); no figure |
| Piston crevice | A store in the model, with HC from crevice fuel | S-SBS99 abstract | FACT (abstract); no figure |
| Crankcase / oil | About 2 g a cylinder lost past the piston over 200-300 s | S-SDS97 abstract | FACT (abstract), 1.8 L I-4, down to −5 °C |
| Crankcase / oil | Up to 1 % of fuel injected in the first 20 min of a light warm-up from room temperature found in the oil; sump fuel up to 1.35 % by mass; it returns via the breather "at a near undetectable rate" | S-DAR97 pp. 25, 41-42 | FACT (secondary, citing its refs 3.4, 4.7) |
| Crankcase / oil | Cylinder-wall films are a source of fuel blow-by into the crankcase | S-WG97 abstract | FACT (abstract; stated as expectation) |

### 3.3 Return to the charge, against temperature

| Figure | Source | Range | Label |
|---|---|---|---|
| About 10 % of the initially unaccounted over-fuelling "shows up later in underfueled cycles as burned fuel or as hydrocarbon emissions" | S-SH95 abstract | room temperature | FACT (abstract). Time scale, cycle span and burned share UNKNOWN |
| Stored fuel peaks at about 0.75 g a cylinder; about 1 g returned over 100 s; the return is poorly mixed and leaves "primarily as unburned hydrocarbons" | S-SDS97 abstract | down to −5 °C, 1.8 L I-4 PFI | FACT (abstract) |
| Mean of that return: 10 mg/s a cylinder | arithmetic on S-SDS97 | same | INFERENCE |
| The stored portion appears "not in the time window of interest" (20 cycles) | S-MA05 p. 49 | −25 to −15 °C traces | FACT |
| Unaccounted fuel decays with coolant rise, not with cycles: about 9-10 % at 100 s, 1 % at 400 s from −15 °C | S-DAR97 Fig. 4.3(b) | −15 °C start | FACT (graph) |
| Restart 90 min after shut-down: HC from residual fuel 16 mg; motored purge after stop 33 mg | S-KC02 abstract | 2.4 L I-4, warm | FACT (abstract); shows a small store, at a warm stop |
| A fuel-interrupt test examined burning the leftover fuel after fuel shut-off | S-LH98 abstract | 2.4 L I-4, room temperature | FACT that the test exists; result UNKNOWN (paywalled) |

### 3.4 Models with a second store

| Model | Source | Numbers | Label |
|---|---|---|---|
| Port film, in-cylinder film and piston crevice stores, to exhaust or crankcase; "empirical constants/functions depend on engine coolant temperature only"; down to −20 °C | S-SBS99, S-SB99J abstracts | Not read (paywalled) | FACT (abstract) |
| Ma's view of that model: "does not originate from experiments, but from an envisioning of the fuel dynamics without concrete data support ... coupling between fuel puddles is not accounted for ... the identifiability of such a model is questionable" | S-MA05 p. 19 | – | FACT |
| Port and cylinder films, quasi-dimensional, multi-component; cold start down to 290 K; compared with a 1.6 L I-4 and a 5.4 L V8 | S-CUR96 abstract | Not read | FACT (abstract); 290 K is +17 °C, above the range in question |
| A "two time constant" fuel film needed "in some practical applications"; mapped "in an extended temperature range" | S-HEN93 abstract | Not read | FACT (abstract); warm-up transients, not cranking |

No source read gives a slow store with its own time constant fed by the cold excess, with values.

## 4. What A9L's gap needs (FACT, runs on this branch; read-only)

`cargo run --release --example cold_start_log -- GUFB/roms/A9L.bin 0xA1 <T> 3`, logs
`stored-fuel-return/a9l-m20-b4.tsv` and `a9l-m7-b4.tsv`. The plant's mixture law gives zero
efficiency from λ 1.6 (`engine.rs` `mixture_efficiency`); at λ 1.3 it gives 0.81. Plant
stoichiometry read from the log is about 14.6. Run header (−20 °C): starter 375 N·m / 212 rpm,
inertia 0.25, film v 0.189, tau 4.44 s, u 0.360, γ 0.5 g acting in full, first combustion 0.706 s.

| Run | Gap charges (port: air mg, fuel burned mg, λ) | Fuel for λ 1.6 / 1.3 | Short of λ 1.6 / 1.3 | Sink held a port at the gap |
|---|---|---|---|---|
| −20 °C, first fire 0.706 s, stalls 2.47 s | 2: 461, 19.5, 1.61; 6: 460, 19.4, 1.62; 1: 462, 15.4, 2.05; 5: 470, 16.2, 1.99; 4: 504, 17.4, 1.98 | 19.7-21.6 / 24.2-26.6 | 0.2-4.4 / 4.8-9.2 mg | 555-647 mg |
| −7 °C, stalls 1.97 s | 3: 339, 9.7, 2.40; 7: 351, 10.4, 2.31; 0: 370, 11.2, 2.26; 2: 409, 13.2, 2.12 | 14.5-17.5 / 17.9-21.6 | 4.3-4.8 / 8.1-8.4 mg | 273-316 mg |

- **FACT (runs):** at −20 °C the engine accelerates from 505 to 641 rpm at λ 0.86-0.91 until
  2.25 s; new fuel then falls to 79, 20 and 0.1 mg a charge and it stops at 2.47 s. At −7 °C the
  speed already falls from 891 to 656 rpm at λ 1.20-1.27 (efficiency 0.85-0.90) before the gap,
  which then ends it at 1.97 s.
- **FACT (runs):** counted from the first injection (0.372 s and 0.276 s), the gap comes after
  35 (−20 °C) and 42 (−7 °C) intake events, in the fifth or sixth engine cycle.
- **INFERENCE (arithmetic):** at the gap speeds a port's charges are 0.19-0.25 s apart, so a store
  returning at Shayler's mean 10 mg/s gives 1.9-2.5 mg a charge. That would cross λ 1.6 at the two
  −20 °C ports short by 0.2-0.3 mg and leave every other gap charge short, and it would not reach
  λ 1.3 anywhere. Shayler's abstract says the return mostly leaves as HC, so the burned share would
  be smaller. What would confirm: S-SDS97's time history of the return (the full text).
- **INFERENCE:** S-SH95's "about 10 %" applied to the sink would be 27-32 mg a port at −7 °C and
  56-65 mg at −20 °C. Delivered within a cycle or two of the gap and burned, that would bridge it.
  Its timing and burned share are UNKNOWN, it is from room-temperature starts, and S-MA05 places
  the return outside 20 cycles at −15 to −25 °C. It cannot carry a rate.
- **INFERENCE:** because a few milligrams a charge decide the start, any return term would decide
  it too. A return with an unsourced rate would be a tuned constant (`AGENTS.md`, simulation rule 4).

## 5. Reading the sources against the plant (INFERENCE unless marked)

- The sink as built matches the only source that speaks to the first 20 cycles cold: Ma's p. 49
  (FACT) keeps the stored mass out of his window, and his film refit (`exit-cold-stall.md` §6.2) was
  fitted on MBFM that would include any return within it. Adding a return on top of that refit would
  count it twice unless the film law were refitted with the return in, and Ma's data cannot
  separate the two (his own p. 19 objection to multi-store models).
- The stores that return on a time scale shorter than a cycle or two are the fast port and valve
  films (S-CAMB, S-TAK06, S-CH08), and the plant's τ-X film already holds them. The slow stores
  (cylinder wall, crevice, oil) return over tens of seconds to minutes (S-SDS97, S-DAR97) and
  mostly as HC (S-SDS97, S-LHC01, S-CH08).
- Temperature: S-SDS97 reaches −5 °C, S-SBS99 −20 °C (constants unread), S-TAK09T −7 °C (areas
  only), S-SH95 room temperature. Nothing read covers −20 °C with a number on the return.
- Engine: every measured return is from I-4s (1.8 L, 2.4 L) or unspecified production vehicles.
  S-CUR96 compared a 5.4 L V8, but only with a film model's transient A/F, and only down to +17 °C.

## 6. Recommendation

**No source gives the return of the stored excess on the sync gap's time scale. Do not build one.**

1. Keep the non-returning sink as built (B4). Its `src` can cite this note: S-MA05 p. 49 for the
   window, S-SDS97 for the slow return that mostly leaves as HC.
2. The A9L stall at −7 and −20 °C stays a blocker. §4 shows how small the margin is: 0.2 to 4.8 mg
   a charge short of the plant's lean limit. The run at −7 °C also loses speed at λ 1.2-1.27 before
   the gap, which this note does not explain; the after-start mixture is the next thing to trace,
   in the ROM and the run, before any plant change.
3. What would settle the return, in order of reach:
   - the full text of S-SH95 (Sampson's MIT thesis 1721.1/34083, behind the MIT firewall today):
     the cycle numbers in which the "about 10 %" returns, and its burned share;
   - S-SDS97 and S-SBS99 full texts: the stored and lost masses against time, and the in-cylinder
     film and crevice coefficients against coolant temperature down to −20 °C;
   - S-LH98's fuel-interrupt result: how much of the leftover fuel burns after the injectors stop;
   - the measurement itself: on a cold-soaked PFI engine (a 5.0 or any PFI V8) at −7 and −20 °C,
     per-cycle burned fuel (cylinder pressure, as Ma's MBFM) and fast-FID exhaust HC through the
     first 20 cycles, with the injectors interrupted for one cycle at cycle 5 (an injector-interrupt
     test like S-CAMB's). The fuel that burns in the interrupted cycle is the return the gap needs.
4. If a sourced rate appears, the shape would be a generic engine-file curve (coolant degC to a
   return time constant and a burned share, `[plant]` keys, all-or-none like the film's), refitted
   jointly with the film law. Its proofs: `a9l_starts_on_combustion_from_the_key_at_minus_20` and
   `routines_a9l` `cold_start` pass with A9L's own sync gap unchanged; `exit_cold_start_routine_passes`
   and `fte1_starts_on_combustion_from_the_key` still pass; every run at or above
   `fuel_pulse_saturation_none` (30 °C) bit-identical; a unit test that the store's total out never
   exceeds its total in. None of this is proposed until the rate is sourced.

## 7. Still UNKNOWN

- The rate, cycle span and burned share of any return in the first 20 cycles below 0 °C.
- The split of Ma's excess between storage and exhaust (S-MA05 gives none).
- S-SBS99's in-cylinder film and crevice constants against coolant temperature.
- Whether γ, the stores or their return scale with port or cylinder size (all figures are from
  I-4s; `exit-cold-stall.md` §4.1).
- Why A9L at −7 °C loses speed at λ 1.2-1.27 before the gap (§4, §6 item 2).
