# BWAK3N2 compact stock: AD7 and pressure feedback

**FACT.** A new AD7 sample does not necessarily update the pressure estimate. With the standard fixed 1600 rpm inputs, 12 direct scans per setting wrote AD7 times 64 to 0386. The three test settings were 320, 512 and 704. With both CA.7 and D8.4 set, all 29 pressure passes per case skipped the filter store at 9:400D. Filtered word 125C retained the initialization value after 9:2F0D. The calculated difference settled at zero.

**FACT.** In a separate control, delaying the waves for 12 scans allowed the filter to run. After six more scans with waves, 1258 held 2104, 5618 or 9132 respectively, in raw units. Switching AD7 from 320 to 704 or the reverse when starting the waves changed 0386 but retained the earlier filtered and difference values. This separates the converter, filter and pressure calculation.

**FACT.** The flow path compared a shut timer of 255 with 12 and skipped its lookup even with positive pressure. The mass and rate stores still executed with zero. The active feedback subtraction did not execute. Error and duty publication remained zero. These results describe the tested startup, not all operating modes.

**INFERENCE.** CRAI8 parsed pages 1653, 1672 to 1676 and 1681 to 1682 support the initialization, pressure, flow and actual-rate interpretation. CRAJ0 and ODAL1FA have similar operations at different addresses with different filter inputs. The 21 new SAD labels identify BWAK3N2 sites only.

**UNKNOWN.** No channel voltage, physical pressure, actual valve flow, active feedback response or harness assignment is established. Positive calculated pressure alone is not evidence of flow.
