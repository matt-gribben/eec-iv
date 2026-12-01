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

---

## 6. Cold port film below 0 °C: second search (2026-11-27, revised the same day once the network was opened)

**Result in one line: one open document holds measured cold-start fuel data down to −25 °C (S-MA05). It supports the present v and tau at −20 and −25 °C, says tau is too short from −15 to 0 °C, and shows that a crank shot delivers about half the share a running pulse does. Nothing measured reaches −30 °C. The Cheng-group theses and Shayler's cold X and tau paper could still not be read.**

Labels as in the header, plus:
- **REPORTED**: stated by a search-result summary only. Not a FACT.
- Graph readings from S-MA05 are mine, from 110-220 dpi renders. Where a figure prints totals, my per-cycle readings sum to within 1 % of them (Figs 2.11, 2.14, 2.16). Fig. 2.12's panels are coarser: about ±4 mg on the burned mass.

### 6.1 What was read, and what still could not be

| ID | Source | Access |
|---|---|---|
| S-MA05 | Qi Ma, *Model based control and efficient calibration for crank-to-run transition in SI engines*, PhD dissertation, Ohio State Univ., 2005. https://etd.ohiolink.edu/acprod/odb_etd/ws/send_file/send?accession=osu1125429289&disposition=attachment | **Full text.** pp. 45-57 (Figs 2.9, 2.11-2.16, Eqs 2.18-2.19), pp. 68-71 (Fig. 3.6), pp. 125-133 (Tables 5.1, 5.3, Figs 5.5, 5.6) |
| S-LAN04 | K. R. Lang, *Effect of fuel properties on the first cycle fuel delivery in a Port Fuel Injected Spark Ignition Engine*, S.M. thesis, MIT, 2004. https://dspace.mit.edu/handle/1721.1/27074 | Abstract only (record page read). The PDF download returned HTTP 429 four times over the session. |
| S-STS95 | Shayler, Teo and Scarisbrick, *Fuel transport characteristics of spark ignition engines for transient fuel compensation*, SAE 950067, 1995. https://saemobilus.sae.org/content/950067 | Abstract only (page read); paper paywalled |
| S-COL96, S-DAR97 | as in the table at the top | Re-read for cold values of S-STS95: none quoted. S-COL96 cites Y. C. Teo's Nottingham thesis (*Mixture ratio control of a spark ignition engine during transient...*, ref. 4.22); it is not in the Nottingham repository. |

Not reached, and why (nothing was worked around):

| Host | Document | How it failed |
|---|---|---|
| dspace.mit.edu | PDFs of Lang 2004, Santoso 2002, Cuseo 2005, Lang PhD 2006 | the site's own firewall: HTTP 429, "service is under heavy load", Retry-After 900 s. The fetch tool also still could not resolve the host; curl reached it. |
| asmedigitalcollection.asme.org | S-SHB10 (Shahbakhti et al. 2010, doi 10.1115/1.4000150) | HTTP 403 |
| saemobilus.sae.org | SAE 950067, 2002-01-2805, 2004-01-3057, 961186, 971656 | reachable; papers paywalled |
| journals.sagepub.com | Shayler, Isaacs and Ma 1992 | HTTP 403 |
| www.researchgate.net, www.scilit.com | abstracts and copies | HTTP 403 |
| api.core.ac.uk | mirrors of the MIT theses | HTTP 429 |
| discovery-pp.ucl.ac.uk | a UCL mixture-preparation thesis | HTTP 403 |
| www.research-collection.ethz.ch | Locatelli's thesis | HTTP 429 |

### 6.2 S-MA05: what it measured (FACT unless marked)

Conditions: cold starts of a "production inline-4 cylinder engine" with port injection (p. 45; maker, displacement, injector and fuel are not stated). Quantities are a cylinder's per engine cycle: RINJ, the raw injected fuel mass, and MBFM, the "measured burned fuel mass" from the exhaust equivalence ratio and the cylinder's air. That they are per cylinder is INFERENCE: Fig. 2.9 gives the cylinder air (GPO) as 450-570 mg at cranking and about 230 mg at idle. Tests were run at −25, −20, −15, −10, −5, 0, 10, 25 and 45 °C (Table 5.1, p. 125); traces are shown for −25, −20, −15 and 25 °C only.

Speed and pressure (Fig. 2.9, p. 46, two starts, temperature not stated): speed passes 1000 rpm within 3-8 firing events of the first and then holds 1300-1800 rpm; manifold pressure falls from about 90 kPa to 20-40 kPa over 30 events. So from the second or third cycle these engines are above the plant's `fuel_film_ref_rpm`.

Caveat the author states (p. 131, footnote 26; Fig. 3.5): MBFM in cycles 1 and 2 is "not accurate due to poor exhaust EQR measurement". Cycles 3 on are his good data.

**Per-cycle traces at −20 °C, four tests (Fig. 2.14 RINJ and Fig. 2.16 MBFM, p. 53-54), mg:**

| Cycle | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | Printed total |
|---|---|---|---|---|---|---|---|---|---|---|---|
| RINJ test 1 | 660 | 678 | 360 | 175 | 152 | 133 | 110 | 102 | 95 | 92 | 2557 |
| RINJ test 2 | 668 | 405 | 225 | 140 | 128 | 113 | 103 | 97 | 93 | 88 | 2071 |
| RINJ test 3 | 882 | 440 | 187 | 157 | 138 | 110 | 103 | 96 | 92 | 92 | 2305 |
| RINJ test 4 | 585 | 458 | 262 | 137 | 130 | 115 | 103 | 95 | 90 | 88 | 2058 |
| MBFM test 1 | 32 | 40.8 | 38 | 36 | 35 | 35.3 | 34.5 | 34 | 33.2 | 32.8 | 352 |
| MBFM test 2 | 22 | 38.5 | 34 | 33.6 | 32 | 31.5 | 30.2 | 29.8 | 29 | 29 | 310 |
| MBFM test 3 | 31 | 37.6 | 36 | 36.3 | 35.7 | 34.7 | 33.3 | 32.6 | 32 | 32.4 | 342 |
| MBFM test 4 | 27 | 38.4 | 38 | 34.4 | 33.6 | 31.4 | 31 | 29.9 | 29.3 | 28.4 | 321 |

**Other traces:**
- −15 °C (Fig. 2.11, p. 49), 20 cycles. RINJ 955, 595, 510, 450, 272, 210, 175, 145, 133, 128, 125, 120, 118, 117, 117, 115, 113, 110, 108, 108 (printed total 4729). MBFM 30, 30, 43, 50, 48, 45, 45, 42, 42, 40, 40, 38, 40, 40, 39, 39, 39, 38, 38, 38 (printed total 800).
- −15 °C, a second test (Fig. 2.12, p. 50, coarse). RINJ 688, 690, 280, 170, 140, 103, 80, then 76 falling to 64. MBFM 45, 46, 42, 38, 37, 35, 34, then 33 falling to 28.
- −25 °C (Fig. 2.12, coarse). RINJ 480, 485, 305, 265, 193, 158, 138, 120, 113, 106, then 101 falling to 84. MBFM 13, 18, 25, 30, 33, 33, 33, 32, 31, then 30.
- 25 °C (Fig. 2.12). RINJ 103, 80, 33, 35, 28, 24, 21, 20, then 19 falling to 17.5. MBFM 21, 28, 22, 21, 19, 18, 15, 16, 17, then 18 falling to 16.

**Burned share of the injected fuel:**

| Coolant °C | First cycle, MBFM(1) / RINJ(1) | First 10 cycles | First 20 cycles | At cycle 20 ("UFF20", Fig. 2.13, p. 51) |
|---|---|---|---|---|
| −25 | 0.027 | | 0.18 | 0.32-0.33 |
| −20 | 0.048, 0.033, 0.035, 0.046 | 0.138, 0.150, 0.148, 0.156 | | 0.35-0.36 |
| −15 | 0.031, 0.065 | | 0.17, 0.22 | 0.37-0.44 |
| 10 | | | | 0.63-0.67 |
| 25 | 0.20 | | 0.64 | 0.84-0.91 |

The first-cycle column carries the author's caveat. The last column is FACT (graph reading); the others are my arithmetic on the readings and the printed totals.

**Text findings:**
- p. 49: at low coolant temperature "a certain amount of the RINJ does not appear in the MBFM", most of it "stored temporally in engine subsystems, while the rest escaped through the exhaust".
- pp. 52-54, the "diminishing return": the burned mass barely moves with the injected mass. At −20 °C, first pulses of 585 to 882 mg give 27 to 32 mg burned.
- Eq. 2.18, p. 54: the author's correction is CINJ = UFF20(ECT) × (1 − (2/π) arctan(RINJ / γ(ECT))) × RINJ. γ rises from 200 mg at 10 °C and above to 500 mg at −20 °C and below (Fig. 5.6 and Table 5.3, p. 130; the table calls them starting values).
- p. 71: the directly delivered share of his film model rises with speed and rises as manifold pressure falls, citing Cowart SAE 2004-01-1915, Lang and Cheng SAE 2004-01-3057 and Santoso and Cheng SAE 2002-01-2805. No values.
- p. 17: "At lower ECTs, such as at −5 °C, fuel utilization efficiency can reach as low as 10%" is his summary of Cowart SAE 2004-01-1915 and Lang and Cheng SAE 2004-01-3057, not his own measurement. It is a secondary quote that puts a temperature on S-LAN04's "less than 10%".
- His identified film parameters (X and the per-cycle return, scheduled by coolant) are not printed.

### 6.3 Reading S-MA05 with the plant's film law (INFERENCE)

Method: the plant's law per cylinder and per cycle, started with a dry port: return = F / N; burned = v × RINJ + (1 − u) × return; F gains (1 − v) × RINJ and loses the return. N is tau in engine cycles. v and N were fitted by least squares to MBFM over cycles 3 on, with u = 0.36 from the engine file. Since the engines ran above 1000 rpm in those cycles, the plant's tau(T) is N × 0.12 s.

| Coolant °C | Data | v | N, cycles | tau, s | rms, mg | N / (1 − u) |
|---|---|---|---|---|---|---|
| −25 | Fig. 2.12, one test, coarse | 0.065 | 56 | 6.7 | 2.9 | 88 |
| −20 | Figs 2.14 and 2.16, four tests | 0.082 | 43 | 5.2 | 3.0 | 67 |
| −15 | Fig. 2.11, one test | 0.068 | 63 | 7.6 | 3.9 | 98 |
| −15 | Fig. 2.12, one test, coarse | 0.110 | 53 | 6.4 | 2.8 | 83 |
| 25 | Fig. 2.12, one test (u = 0.09) | 0.47 | 17 | 2.0 | 0.9 | 19 |

What the fits can and cannot carry:
- **Only N / (1 − u) is fixed by the data, not N.** Over 10-20 cycles the film barely drains, so a smaller u with a longer tau fits as well (at −20 °C: u = 0 gives 8.5 s, u = 0.6 gives 2.9 s). The tau column holds only with the file's u, which the file labels an upper bound.
- **The present curve at −20 °C (v 0.07, tau 5.0 s) reproduces all four tests** to 2.8-3.7 mg rms over cycles 3-10, as well as the best fit does. At −25 °C the present curve read by interpolation (0.058, 6.5 s) fits to 3.0 mg. The placeholder was chosen before this data was seen.
- **At −15 °C the present curve (0.088, 4.2 s) burns too much**: 1126 mg against 744 measured over cycles 3-20 of Fig. 2.11, and 713 against 580 for Fig. 2.12. Both tests want 6.4-7.6 s.
- tau shows no trend from −25 to −15 °C: 5.2-7.6 s, with the scatter between tests as large as any slope.
- **The crank shot delivers about half the fitted share.** First-cycle ratios are 0.027-0.065 against fitted 0.065-0.11. Eq. 2.18 gives the same factor: with γ = 450-500 mg, a 660 mg pulse is delivered at 0.38-0.41 of the small-pulse rate and a 92 mg pulse at 0.87-0.88. A single v(T) cannot hold both. The first-cycle ratios carry the author's measurement caveat, so this is two lines of evidence, neither clean.
- The 25 °C fit (0.47, 2.0 s) does not agree with S-COL96 at 30 °C (0.24, 0.87 s). The transient there is small and the engine differs. Read it as a warning that this method's v is uncertain by about a factor of two; the cold fits have much larger transients to work on.
- Other limits: one engine of unknown size and fuel; the law has one sink, where S-TAK09 reports a cylinder film a third the size of the port's.

### 6.4 Abstracts read, and search summaries

- **S-LAN04 (FACT, abstract):** "only a small fraction of the injected fuel mass contributes to the combustible mixture; the fraction is less than 10% at cold ambient temperatures". Method: skip-firing to imitate the first cranking cycle on a production PFI engine, four fuels of Driveability Index 1083-1257. The abstract does not give the temperature. S-MA05 p. 17, summarising Lang and Cheng's paper, puts 10 % at about −5 °C (FACT, secondary quote). S-MA05's first-cycle ratios (0.03-0.065 at −15 to −25 °C, 0.20 at 25 °C) agree with it.
- **S-STS95 (FACT, abstract):** tau and x were determined "for engine warm-up conditions following cold starts at temperature down to −30°C", by perturbing the injection rate and recording the AFR response, over ranges of temperature, speed, AFR and load. "Temperature and speed have greatest influence, AFR and load effects are small." **This is the paper that holds tau(T) and X(T) to −30 °C and their speed dependence.** It is the Ford and Nottingham group whose 30-80 °C data the plant already uses.
- REPORTED only: S-SHB10 (X and tau_f fall as coolant or speed rises, −15 to 82 °C); S-SIM92, Shayler, Isaacs and Ma 1992 (cranking to −20 °C, airborne fuel "a small percentage", first-fire limit near 35:1 at the plug); S-TAK09, Takahashi et al. 2009 (first cycle: 64 % port film, 24 % cylinder film, 12 % burned; temperature not given); S-SC02, Santoso and Cheng SAE 2002-01-2805 (about ten times the warm stoichiometric fuel at low temperature).

### 6.5 Secondary questions

- **tau against speed below 1000 rpm and at cranking: not found as numbers.** FACT, qualitative: speed is one of the two strongest influences on tau and x (S-STS95 abstract); the directly delivered share rises with speed and with falling manifold pressure (S-MA05 p. 71). Holding tau in seconds below `fuel_film_ref_rpm` stays unsourced. S-STS95 is the document to read.
- **Hot first-cycle share: well above 0.47 (INFERENCE).** S-MA05 Fig. 3.6 (p. 69): in 100 hot restarts the first firing event took 22-38 mg of fuel and gave an IMEP of 200-950 kPa, mostly 400-900. Cranking air is 450-570 mg a cylinder (Fig. 2.9, temperature not stated), so stoichiometric fuel is 31-39 mg, less for hot air. The engine therefore fired strongly on 0.6-1.2 times stoichiometric fuel. A charge that gives 400 kPa or more cannot be much leaner than lambda 1.4, so at least about 0.7 of a 25-30 mg shot reached it. Unknowns: the coolant temperature of a "hot restart" and its cylinder air are not given. This agrees with S-COL96 p. 32 (fuel on hot closed valves evaporates before they open and is left out of X), and with FTE1 supplying 0.90 of stoichiometric, which is a cross-check only.
- **Lean limit of the first fire.** S-SIM92's 35:1 at the plug (REPORTED) is lambda 2.4, against the plant's 1.6 on the cylinder mean. S-MA05 sets the first two cycles to an equivalence ratio of 0.7 "at the lean limit" (p. 131), lambda 1.43, for his identification. Neither moves the plant's limit by itself.

### 6.6 Proposed points

The v points are the running-pulse share, which is what the curve is above 30 °C (S-COL96, a running engine) and what S-MA05's good cycles measure. Cross-check only, not a source: FTE1's first-cycle window (research fte1-cold-start-v4r.md section 5.3) is 0.032-0.10 at −20 °C and 0.018-0.056 at −30 °C.

**v(T)**

| Coolant °C | Now | Proposed | Label | Basis |
|---|---|---|---|---|
| 0 | 0.15 | 0.165 | INFERENCE (interpolation) | line from 0.09 at −15 °C to 0.25 at 16 °C; S-MA05 tested at 0 °C but shows no trace |
| −7 (present breakpoint) | 0.12 | 0.13 | INFERENCE (interpolation) | the same line |
| −10 | none (0.108) | 0.115 | INFERENCE (interpolation) | the same line |
| −15 (new breakpoint) | none (0.088) | 0.09 | INFERENCE (fit) | S-MA05 Figs 2.11 and 2.12: 0.068 and 0.110 |
| −20 | 0.07 | 0.08 | INFERENCE (fit) | S-MA05 Figs 2.14 and 2.16, four tests: 0.082 (0.072-0.086 as u goes 0.6 to 0); the present 0.07 fits as well |
| −30 | 0.045 | 0.055 | INFERENCE, weak; not measured | the −15 to −25 °C fits (0.09, 0.08, 0.065) carried 5 °C past the coldest test |

The changes from the present values are inside the scatter of the fits. The finding is that the present values are supported, not that they should move.

Src text for `[plant.fuel_vapour_share]`, to replace the sentence that starts "-30 to 0 degC: PLACEHOLDER":

> -25 to -15 degC: INFERENCE, the plant's own film law fitted per cycle to the injected and burned fuel of cold starts of a production inline-4 PFI engine, Qi Ma 2005 (Ohio State PhD) Figs 2.11, 2.12, 2.14 and 2.16 (traces read from the graphs, FACT; cycles 3 on, above 1000 rpm; u from this file): 0.065 at -25, 0.08 at -20 (four tests), 0.07 and 0.11 at -15 degC. -30 degC: INFERENCE, weak, that trend carried 5 degC past the coldest test; not measured. -10 to 0 degC: interpolated from 0.09 at -15 degC to the 16 degC point. This is the share of a running pulse: Ma's first-cycle ratios are about half of it (0.027 at -25, 0.033-0.048 at -20, 0.031-0.065 at -15, 0.20 at 25 degC, which the author flags as poorly measured) and Lang 2004 (MIT S.M. thesis, abstract) gives under 10 % for the first cycle cold, so the plant overstates a cold crank shot's vapour by about two until v falls with the injected mass (Ma Eq. 2.18). One engine of unknown size and fuel (emulator/docs/plans/evidence/cold-start/film-sources.md section 6)

**tau(T)**

| Coolant °C | Now | Proposed | Label | Basis |
|---|---|---|---|---|
| 0 | 2.0 s | 3.2 s | INFERENCE (interpolation) | log-linear from 6.0 s at −15 °C to S-COL96's 0.87 s at 30 °C |
| −7 (present breakpoint) | 3.0 s | 4.3 s | INFERENCE (interpolation) | the same line |
| −10 | none (3.5 s) | 4.8 s | INFERENCE (interpolation) | the same line |
| −15 (new breakpoint) | none (4.2 s) | 6.0 s | INFERENCE (fit) | S-MA05 Figs 2.11 and 2.12: 7.6 and 6.4 s |
| −20 | 5.0 s | 6.0 s, or leave 5.0 s | INFERENCE (fit) | its own four tests give 5.2 s; 6.0 s is the value pooled over −25 to −15 °C (5.2-7.6 s, no trend) |
| −30 | 8.0 s | 6.0 s | INFERENCE, weak; not measured | held at the pooled value: the fits show no rise from −15 to −25 °C to carry on |

All of these hold only with u = 0.36. What the data fix is tau / (1 − u): about 8 s at −20 °C and 10-12 s at −15 and −25 °C.

Src text for `[plant.fuel_film_tau]`, to replace the sentence that starts "-30 to 0 degC: PLACEHOLDER":

> -25 to -15 degC: INFERENCE, the plant's own film law fitted per cycle to the injected and burned fuel of cold starts of a production inline-4 PFI engine, Qi Ma 2005 (Ohio State PhD) Figs 2.11, 2.12, 2.14 and 2.16 (traces read from the graphs, FACT; cycles 3 on, above 1000 rpm, so seconds = cycles x 0.12): 6.7 s at -25, 5.2 s at -20 (four tests), 7.6 and 6.4 s at -15 degC, no trend, pooled to 6.0 s. The data fix tau / (1 - u), about 8 to 12 s, so these values hold only with this file's u of 0.36 there. -30 degC: INFERENCE, weak, held at 6.0 s; not measured. -10 to 0 degC: log-linear interpolation from 6.0 s at -15 degC to the 30 degC point. One engine of unknown size and fuel. Shayler, Teo and Scarisbrick, SAE 950067 (abstract only) measured tau and x after starts down to -30 degC and against speed; it is the open source for this range (emulator/docs/plans/evidence/cold-start/film-sources.md section 6)

### 6.7 Still open, and what would close each

| Open item | State | Document to read |
|---|---|---|
| v and tau at −30 °C | not measured anywhere I could read; the proposed points are extrapolations | S-STS95 (SAE 950067), paywalled |
| tau(T) and X(T) measured directly, −30 °C to warm, and against speed | abstract only | S-STS95; Y. C. Teo's Nottingham thesis (not in the repository); S-SHB10 (ASME, HTTP 403) |
| the split between tau and u | the cold fits fix only tau / (1 − u) | a longer trace than 20 cycles, or S-STS95's tau from perturbation tests |
| the first-cycle share against temperature and injected mass | S-MA05's first-cycle ratios are flagged by their author; S-LAN04 is an abstract | S-LAN04 and Santoso 2002 (dspace.mit.edu, HTTP 429); Lang and Cheng SAE 2004-01-3057 |
| v falling with the injected mass | measured (S-MA05 Eq. 2.18, Figs 2.14-2.16); in the plant since build B4 as `[plant.fuel_pulse_saturation]`, with v and tau refitted with it in (`exit-cold-stall.md` section 6) | γ(T) for any engine but Ma's; its scaling with port or cylinder size |
| hot first-cycle share | bounded below at about 0.7 by INFERENCE from S-MA05 Fig. 3.6 | Cowart SAE 2004-01-1915; the Cheng-group theses |
| tau below idle speed and at cranking | not found | S-STS95 |
| a cylinder film | reported by S-TAK09 (not read) | Takahashi et al. 2009, Review of Automotive Engineering 30, 355-361 |
