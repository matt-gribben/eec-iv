# Port fuel film (wall wetting) and starter figures: sourced values

Time-boxed search (about 30 min), 2026-11-27. Labels:
- **FACT**: read by me in the named source. "Full text" means I read the document itself; "abstract" or "summary" means I only saw an abstract or a search or fetch summary.
- **INFERENCE**: derived by me, with the reasoning given.

Graph readings are my own reads of scanned figures, to about ±0.03 on X, ±0.05 s on tau, and ±3 percentage points on percentages.

## Primary sources actually read (full text)

| ID | Source | Access |
|---|---|---|
| COL | M. J. F. Colechin, *Heat transfer and fuel transport in the intake port of a spark ignition engine*, PhD thesis, Univ. of Nottingham, 1996 (supervisor P. J. Shayler). Ford 1.8 L 16V Zetec head on a single-cylinder rig. PDF: https://repository.nottingham.ac.uk/server/api/core/bitstreams/01e8c23c-1325-43dc-babb-c4e410b4fe11/content (record: https://eprints.nottingham.ac.uk/35983) | Full text. Ch. 4 pp. 24-33; Fig. 4.12 p. 127 |
| DAR | N. J. Darnton, *Fuel consumption and pollutant emissions of spark ignition engines during cold-started drive cycles*, PhD thesis, Univ. of Nottingham, 1997 (Shayler group). Ford engines with the **production EEC-IV** cold-start strategy. PDF: https://repository.nottingham.ac.uk/server/api/core/bitstreams/d3679b27-dffb-4a58-813a-f13123580fed/content | Full text. Ch. 3 pp. 25-28; Ch. 4 pp. 37-42; Figs 4.3 and 4.4 (PDF pp. 158-159) |
| F93 | Ford 1993 Mustang Workshop Manual, Section 03-06 Starting System, specifications. https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSPB/~MUS~LEN/19/SPB36013.HTM | Fetched page (direct curl blocked; read through a fetch tool) |
| F94 | Ford 1994 Mustang Workshop Manual, Section 03-06. https://www.fordservicecontent.dealerconnection.com/pubs/content/~WSRB/~MUS~LEN/19/SRB36023.HTM | Same as F93 |
| F05 | Ford 2005 Mustang Workshop Manual, 303-06 Starting System, Specifications (1 page PDF, © 2004 Ford). https://themustangsource.com/service_man/Powertrain/Engine/303-06_Starting_System/SPECIFICATIONS.pdf | Full text |

## Model mapping (INFERENCE)

COL uses the Aquino / Hires-Overington parameters (COL p. 25):
- **X** = fraction of the injected fuel initially deposited on the port and valve surfaces.
- **tau** = film transfer time constant, with film outflow = film mass / tau.

Mapping onto the requested model:
- **v(T) ≈ 1 − X(T)** in a running, near-warm engine.
- The Aquino model has no u term. Fitting X and tau to UEGO AFR traces implicitly assumes u ≈ 0. Treat v = 1 − X as an upper bound when the engine is cold.
- COL p. 32 notes a measurement caveat: with closed-valve injection, fuel that lands on the hot backs of the valves evaporates before the valves open, so it is excluded from X. X therefore depends on injector targeting as well as temperature.

---

## 1. v(T): fraction of injected fuel reaching the charge on its first pass

### 1a. Running engine, 30-80 °C coolant (COL Fig. 4.12(b), p. 127)

COL Fig. 4.12(b) gives X. Test conditions: 1000 rpm, MAP 0.79 bar, stoichiometric mean AFR, lean-to-rich fuel steps, mean of two warm-ups. The X values are FACT (graph reading). The v = 1 − X column is INFERENCE.

| Coolant °C | X pencil beam | X single-pintle single-spray | X twin-spray | X 4-hole | **v = 1−X, single-spray** (INFERENCE) | v range across the 4 injectors (INFERENCE) |
|---|---|---|---|---|---|---|
| 30 | 0.69 | 0.76 | 0.76 | 0.77 | 0.24 | 0.23-0.31 |
| 40 | 0.72 | 0.73 | 0.78 | 0.69 | 0.27 | 0.22-0.31 |
| 50 | 0.73 | 0.67 | 0.57 | 0.72 | 0.33 | 0.27-0.43 |
| 60 | 0.77 | 0.59 | 0.58 | 0.67 | 0.41 | 0.23-0.42 |
| 70 | 0.70 | 0.57 | 0.54 | 0.65 | 0.43 | 0.30-0.46 |
| 80 | 0.69 | 0.53 | 0.42 | 0.60 | 0.47 | 0.31-0.58 |

COL p. 32 (FACT, text): "At lower coolant temperatures the X values for the four injectors converge ... to a higher value than those produced with a fully warm engine ... probably as a result of fuel condensing on the cold port walls."

### 1b. Cranking and first cycles, below 30 °C (sparse)

| Condition | Value | Source | Label |
|---|---|---|---|
| Cranking, first few cycles, 16 °C | **25-30 %** of injected fuel is in vapour form in the cylinder | Shayler, Isaacs & Ma, "The variation of in-cylinder mixture ratios during engine cranking at low ambient temperatures", Proc IMechE D 206 (1992) 55-62, quoted in DAR p. 25 and p. 27 ("at 16°C only 25-30% of the injected fuel is in vapour form inside the cylinder during the first few cycles of cranking") | FACT (secondary quote; I did not read the original). The original abstract (Scilit) says the study went down to −20 °C and that airborne fuel is "a small percentage" of the fuel supplied. |
| First cycle, room temperature | Production strategies inject **about 5×** the required fuel in the first 1-2 cycles | Sampson & Heywood SAE 950678, quoted in DAR p. 25 | FACT (secondary). INFERENCE: implies an effective first-cycle delivery of about 0.2 at room temperature. |
| First cycle, "cold ambient temperatures" | Delivery fraction **< 10 %** | K. R. Lang, MIT S.M. thesis 2004, https://dspace.mit.edu/handle/1721.1/27074 | REPORTED, not read: this came from a search-result summary of the record. The DSpace record page I fetched says only "only a small fraction of the injected fuel mass contributes". The temperature meant by "cold" is not stated, and the full text was blocked (HTTP 429). |
| First cycle versus temperature and injected amount | Delivery efficiency "decreased significantly with temperature" and fell as the injected amount rose; at low temperature, fuel about an order of magnitude above the warm stoichiometric amount was needed | Santoso & Cheng SAE 2002-01-2805 abstract, https://saemobilus.sae.org/content/2002-01-2805 | FACT (abstract, qualitative only) |
| Same | Delivery fraction increased with ECT and decreased as injected fuel increased | Lang & Cheng SAE 2004-01-3057 abstract | FACT (abstract, qualitative only) |

The table above contains **no readable numeric v at −30, −20, −10 or 0 °C**. A modelling suggestion, labelled INFERENCE: anchor the curve at about 0.25 near 16-20 °C during cranking, 0.24-0.47 for 30-80 °C in a running engine (1a), and below 0.10 for "cold" (Lang). The Lang figure is REPORTED, not read, so treat that last anchor as weak. Note also that v falls as the injected mass rises (Santoso & Cheng; Lang & Cheng), so v should be a function v(T, m_inj) or v(T, film load), not of T alone.

---

## 2. tau(T): film time constant (s)

### 2a. Running engine (COL Fig. 4.12(a), p. 127)

Same conditions as 1a: 1000 rpm, MAP 0.79 bar, stoichiometric. Values are FACT (graph reading).

| Coolant °C | tau pencil beam (s) | tau single-spray (s) | tau twin-spray (s) | tau 4-hole (s) |
|---|---|---|---|---|
| 30 | 0.92 | 0.87 | 0.72 | 1.19 |
| 40 | 0.79 | 0.68 | 0.65 | 1.04 |
| 50 | 0.76 | 0.62 | 0.62 | 0.92 |
| 60 | 0.68 | 0.64 | 0.58 | 0.77 |
| 70 | 0.80 | 0.52 | 0.44 | 0.63 |
| 80 | 0.72 | 0.57 | 0.52 | 0.57 |

INFERENCE: at 1000 rpm one cylinder sees one intake event every 0.12 s, so tau ≈ 0.5-1.2 s corresponds to about 4-10 engine cycles.

### 2b. Mechanisms and dependencies (FACT unless marked)

- At full warm-up the tau values converge, and evaporation is the main transport mechanism. At low temperature, film flow to the valve seat acts in parallel with evaporation (1/tau = 1/tau_flow + 1/tau_vap, after Monden & Kataoka). That parallel path keeps tau from growing as fast as evaporation alone would suggest, and how much depends on injector targeting. Source: COL pp. 30-31, Eq. 4.1 (full text).
- Speed, load and airflow: COL tested a range of MAP and AFR values, but says those trends "have been shown to be inaccurate" because of UEGO errors at extreme conditions (COL p. 29). No usable MAP or speed dependence is available from COL.
- Patent literature (search-result summaries only, not read): one US patent models tau as decreasing with air mass flow and film temperature and increasing with manifold pressure (search hit on https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/6003496; I did not verify which patent in the result set made the claim). US 5735249 says tau is a calibratable function of engine temperature and time since start, and some X/tau combinations make the compensator unstable. Label: summary only.
- INFERENCE: in a model, express tau as a number of cycles that scales weakly with airflow, rather than as fixed seconds. The COL data were taken at a single speed, so that scaling is not sourced.

### 2c. Below 30 °C
Not found. COL measured only 30-80 °C.

---

## 3. u(T): unburned or lost share and cold over-fuelling

### 3a. "Unaccounted for" fuel during warm-up from −15 °C (DAR, Ford production EEC-IV strategy)

Definition (DAR pp. 38 and 42, FACT): "unaccounted for" fuel = (fuel injected − fuel detected by the tailpipe UEGO) / fuel injected. It includes:
- fuel stored in port and cylinder films;
- fuel lost to the oil (up to 1 % of the fuel injected in the first 20 min of a light-load warm-up from room temperature);
- HC that the UEGO does not see.

It is therefore an **upper bound on u**, not u itself (INFERENCE).

Fig. 4.3(b) conditions: fixed throttle, 1750 rpm, imep 4.1 bar, start at −15 °C, standard EEC-IV cold-start AFR strategy. The Fig. 4.4(a) caption gives the same conditions and names the engine as a "2 litre DOHC 8V". Treating Fig. 4.3 as the same engine and test is INFERENCE from the matching conditions; the Fig. 4.3 caption does not name the engine.

Both columns are FACT (my readings from Fig. 4.3(b), re-read from a 200 dpi render). ECT comes from the ECT trace on the same axes (right scale), so the pairing of loss with ECT is direct. The rise is **not** linear: ECT climbs fast at first, then flattens near the thermostat at about 90 °C after about 470 s.

I cross-checked the readings against the measured trace in Fig. 4.4(a), the same test: it also shows about 10 % at t ≈ 100 s, so the two figures agree.

| t (s) | ECT (°C, read) | Unaccounted fuel (% of injected) |
|---|---|---|
| 0 | −15 | 33-45 (spike) |
| 50 | about 1 | about 19 |
| 100 | about 16 | about 9-10 |
| 150 | about 31 | about 5 |
| 200 | about 49 | about 3-4 |
| 300 | about 69 | about 2 |
| 400 | about 86 | about 1 |
| ≥500 | about 90 (thermostat cycling) | about 0-1 |

Fig. 4.4(b) gives the same start temperature (−15 °C) at 2400 rpm, imep 5.9 bar and constant tailpipe AFR, so there is no enrichment. The unaccounted share peaks at about **16 %** and is about 1 % by about 200 s (FACT, graph). DAR p. 41 (FACT): with the EEC-IV enrichment strategy, the unaccounted fraction is "much more significant". Unaccounted fuel scales with the fuel injected.

**Correlation reported by DAR** (pp. 38-40, Eqs 4.3-4.5, credited to Shayler, Duggleby & Scarisbrick, 6th EAEC Congress 1997; FACT, transcribed from the page image):

- Unaccounted % = A · exp(ΔECT / −β) × 100, where ΔECT is the coolant rise since start.
- A = m_inj · (−0.2 N + 1300 − 6 T)², with N in rpm, T the start temperature in °C and m_inj the fuel per stroke in kg.
- β = 1 / [0.51 + 0.012 T − 0.00011 T²] + 120000 m_inj.
- Trends: A rises as start temperature falls, rises with fuel per stroke, and falls with speed.

My check against the figures (all INFERENCE; my arithmetic):

**A, the peak loss, reproduces if it is read as a percentage.** The printed "× 100" then looks redundant.
- Fig. 4.4(a): the at-start injected flow is about 0.0021 kg/s (Fig. 4.3(a)), which at 1750 rpm on 4 cylinders is m_inj ≈ 36 mg per injection. Then A = 36e-6 × (−350 + 1300 + 90)² ≈ **39**, against a measured peak of about 35-45 % and a predicted curve starting at 35 %.
- Fig. 4.4(b): at 2400 rpm and −15 °C, the measured peak of about 16 % needs m_inj ≈ 19 mg. That is plausible for about 0.5 L per cylinder at part load, but I did not verify it from the source.
- Usable form (INFERENCE): peak loss % ≈ m_inj[kg] × (1300 − 0.2 N − 6 T_start)².
- Examples with m_inj = 36 mg and N = 1750 (INFERENCE, extrapolated outside the one −15 °C start I saw): T_start = 20 °C gives about 22 %; −30 °C gives about 48 %.
- The temperature range over which the correlation was fitted is not stated in DAR.

**β, the decay constant, does NOT reproduce.** The formula gives β ≈ 7.6 °C (T = −15, m_inj = 36 mg), so the loss would fall to about 2 % of its peak by ΔECT ≈ 31 °C (t ≈ 100 s). The measured ratio there is about 0.26, which implies β ≈ 23-26 °C. So do not use the β coefficients. If needed, use the measured decay from the table above.

### 3b. Fuel-mass ratio in the first seconds (DAR Fig. 4.3(a), FACT graph, rough)

At t ≈ 0 the injected flow is about 0.0021 kg/s against about 0.0012 kg/s detected in the exhaust. INFERENCE: the injected flow is about 1.8 × the exhaust-detected flow just after a −15 °C start. Over the warm-up the commanded AFR rises from about 9-10 to the warm 14.2 by about 200 s.

### 3c. Not found
I found no clean u(T) that separates unburned fuel from film storage, and no "over-fuelling needed for λ = 1" curve from −30 to 90 °C. Shayler, Davies & Scarisbrick SAE 971656 ("An audit of fuel utilisation during the warm-up of SI engines", cited DAR ref 4.1) is the paper that splits storage from oil and exhaust losses. I could not get it.

---

## 4. Starter motor

| Item | Value | Source | Label |
|---|---|---|---|
| Applicability of the Ford rows | The spec pages do not name an engine. The 1993 Mustang was sold with 2.3 L I4 and 5.0 L V8; the 2005 with 4.0 L V6 and 4.6 L 3V V8. | general knowledge | INFERENCE: which engine each spec belongs to is unconfirmed |
| 1993 Mustang, motor diameter | 101.6 mm (4 in) | F93 | FACT |
| 1993 Mustang, normal engine cranking speed | **140-220 rpm** | F93 | FACT |
| 1993 Mustang, current under normal load | 130-220 A | F93 | FACT (pairing of label and value by column order is INFERENCE; the fetch returned labels and values separately) |
| 1993 Mustang, minimum stall torque at 5 V | **14.7 N·m (11.0 lb-ft)** | F93 | FACT (same pairing caveat). INFERENCE: this is a bench test at the starter drive, i.e. at the pinion. Ford's test procedure was not read. |
| 1993 Mustang, max load / no load current | 800 A / 70 ± 10 A | F93 | FACT (pairing caveat) |
| 1993 Mustang, starter type | The page text calls it a "permanent magnet gear-reduction starter motor with a solenoid-actuated drive" | F93 section page SPB36001 (fetch summary) | FACT (fetch summary). The type is unresolved. My own expectation, unsourced, is that a 4 in. motor suggests the older positive-engagement unit. |
| 1994 Mustang | Same figures (140-220 rpm, 14.7 N·m at 5 V, 130-220 A, 800 A, 70 ± 10 A) but 78 mm (3 in) motor diameter | F94 | FACT (pairing caveat) |
| 2005 Mustang (engine not named on the page) | Cranking speed **100-140 rpm**; no-load 60-80 A; normal load 130 A; max 400 A; max circuit drop 0.5 V | F05 | FACT (full text) |
| 2019 Ranger 2.3 EcoBoost | 200-250 rpm; 60-80 A no-load; 130-190 A normal; 800 A max | https://servicemanuals-backend.fly.storage.tigris.dev/manuals/Ford/Ranger/2019/PX3/303-06%20Starting%20System%20-%20Specifications.pdf | REPORTED, not read (search summary only) |
| Ring gear : pinion | "usually 15:1 to 20:1"; example 9-tooth pinion to 166-tooth ring = 18:1 | Halderman textbook lecture slides, Fig. 52-22: https://www.slideshare.net/slideshow/halderman-ch052-lecture/9501694 | FACT (fetch summary) |
| Small-block Ford (302) flexplate or flywheel teeth | 157 (13.28 in) or 164 (14.25 in) | Speedway Motors flexplate guide: https://www.speedwaymotors.com/the-toolbox/ford-flexplate-identification-guide/60882 | REPORTED, not read (search summary) |
| Internal reduction in gear-reduction starters | 3.73:1 to 4.4:1 typical (aftermarket); e.g. Tilton V8 unit 2.2 kW with 3.75:1 | EngineLabs article https://www.enginelabs.com/?p=38348; JEGS Tilton listing | REPORTED, not read (search summary; aftermarket, not OEM) |
| INFERENCE: overall pinion-to-crank ratio for a 302 | 157/10 = 15.7 or 164/10 = 16.4 if the pinion has 10 teeth; with 9 teeth, 17.4 or 18.2 | arithmetic | INFERENCE. The pinion tooth count for the OEM Ford starter was not confirmed. |
| INFERENCE: crank torque at stall | 14.7 N·m × 15.7 ≈ 230 N·m at 5 V at the starter. This is a minimum spec under a reduced-voltage test, not a design stall figure. | arithmetic | INFERENCE |
| Cold cranking torque requirement | Down to −30 °C. For a V8, gas torque dominates the cranking-torque requirement, and it peaks when the engine stops at IVC. | SAE 2007-01-1967 abstract, https://saemobilus.sae.org/content/2007-01-1967 | FACT (abstract; no numbers given) |

---

## 5. Could not find (or could not read)

- **v(T) below 30 °C as numbers.** The best candidates are the Cheng-group MIT theses:
  - Lang 2004, handle 1721.1/27074;
  - Santoso 2002, handle 1721.1/89880;
  - Cuseo 2005, https://dspace.mit.edu/bitstream/1721.1/32380/2/61523066-MIT.pdf;
  - Lang PhD 2006, handle 1721.1/36191.

  DSpace returned HTTP 429 (rate limit, Retry-After 900 s) throughout the session, including a final retry of Lang and Cuseo. A later retry may work. I expect, but have not confirmed, that these theses contain delivery-fraction-versus-ECT plots; the Lang abstract says it tested "a range of cold start temperatures". CORE mirrors were Cloudflare-blocked.
- **SAE papers** (Santoso & Cheng 2002-01-2805, Curtis 961186, Aquino 810494, Hires & Overington 810495, Takeda 950074, Shayler 971656, Onder et al. 980792 *Wall-wetting parameters over the operating region of a sequential fuel-injected SI engine*): paywalled; I saw abstracts only.
- **Locatelli's ETH thesis** (research-collection.ethz.ch, eth-27550-02.pdf, wall-wetting parameters over the operating map) returned only a JavaScript app shell to curl. It is worth retrying in a browser, since it likely tabulates kappa and tau against speed, load and temperature.
- **tau(T) below 30 °C**, and tau against speed or MAP from a readable table.
- **A u(T) that excludes storage and oil dilution.** DAR's "unaccounted for" share is the closest proxy.
- **Starter:**
  - free (no-load) speed in rpm;
  - a full torque-speed curve;
  - cranking speed at −30 °C for any Ford engine;
  - the OEM pinion tooth count for the 4.6 or 302 starter;
  - Bosch Automotive Handbook starter figures (no readable copy found).
- **A "minimum starting speed about 100 rpm" claim** came from a search snippet of a course page that returned a login screen, so it is unverified and not used.
