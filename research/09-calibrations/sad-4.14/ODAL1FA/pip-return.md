# ODAL1FA: selected charge after loss and return of PIP

**FACT, scope.** This is a fixed-input emulator test at a commanded 1,200 rpm with a conditional 5.4 L engine point, not a running shaft. After 16 writes to 10BA at 0:50E1, HSI0 was held low, with HSI6 either continuing or also paused. All six tests resumed 16 selected writes. Each was checked against the source store, its time, selector bits, live RAM and paired speed.

**FACT, three distinct events.** The cell marks an aging fill stale after 50 model ms. No new fill occurred in the gap, even as the background refreshed 10BC. Live 0186 updated once more at 0:344F and held 4800 raw. Both long low-held tests reached timer 1620 = 819 at 0:33AF and cleared 0186 at 0:33CF about 798 model ms after publication 16. Filtered 0194 cleared next at 0:33DA, followed by 1096 and 11D6. The separate background test at 8:3376 requires strictly more than 819 before clearing 12D4 and reopening crank preparation.

**FACT, return.** The first returning fill is not necessarily a new calculation. At 250 ms, two transitions selected 075A from 8:397E during the gap, still paired with the pre-return speed. At 1.25 s, four transitions selected 075C newly prepared during the gap at 8:33B5. The first fresh fill had zero speed and model status `stopped`; the second was `conditional`, and the fourth switched to 075A. Restoring both generators immediately after the first 0186 clear instead took two transitions and reused the boot 075C, identical in value but not age. A release-high control added a rise and changed the last nonzero speed from 4800 to 9166 raw.

**INFERENCE.** Eligibility depends on both the background counter reset and the configured falling edge. The sequence agrees with the related CRAI8 reference, parsed pages 1895, 2243–2244 and 2265, but the thresholds and sites above were checked independently in ODAL1FA. The companion `x2-pip.dir` adds 15 SAD symbols without changing instruction boundaries or targets.

**UNKNOWN.** Real pulse phase, timer units on hardware, engine configuration, restart torque and physical stall are not established. The model's freshness policy is not an ECU timeout.
