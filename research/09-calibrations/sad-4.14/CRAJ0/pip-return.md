# CRAJ0 AOL3 | PIP loss and return

**FACT:** Stock-image simulations at the 1200 rpm setting stopped HSI0 alone or both HSI0 and HSI6 after publication 16. No further selected charge reached 01A0 during the interruptions. A 250 ms gap returned directly to the alternate input for all 16 subsequent publications. After 1.25 s the first eight used the crank input and the next eight used the alternate input. The initial sequence had instead used eight crank, two normal and six alternate inputs.

**FACT:** At 8:3F89 the firmware takes the timeout path when 15A6 reaches or exceeds 0x0333. The raw speed clear occurred about 818 to 820 ms after input suspension in these tests. The filtered and averaged speed clears, stall indication at 116E.6, and one-pass event at 009C.7 are separate operations. A saved 019E copy is not a new 0:4031 publication. The air-charge age tests at 0:77F6 and 0:7806 use a strict greater-than comparison.

**INFERENCE:** Timing depends on input phase and background scheduling. The conditional cell's 50 ms freshness limit is not a controller timeout. A newly published charge can still carry zero or earlier speed. All 36 symbols in x2-pip.dir were reached in fixed-input replays and verified with SAD 4.0.14.3 against AOL3. They supplement the matching directives without changing code.

**UNKNOWN:** These runs do not establish real sensor phasing, vehicle stall or restart behavior, or physical airflow. A simulated shaft remaining stale after a gap is not evidence that the controller stopped publishing.
