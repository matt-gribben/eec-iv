# CRAJ0 research

The [strategy ledger](./ledger.toml) groups AOL3 and LAQ2 under one 8065 code signature. The [technical notes](./technical-notes.md) cover **AOL3 only**. A matching code signature does not establish identical calibration values.

| Question | Evidence |
|---|---|
| Why do the two periodic requests use different time references? | [Timer scale and scheduling](./technical-notes.md#timer-scale-and-scheduling) |
| Which routines run on each of the 16 foreground phases? | [Foreground phases](./technical-notes.md#foreground-phases) |
| Which charge word feeds a particular load calculation? | [AOL3 foreground selection and background copy](./charge.md) |
| Where do ADC acquisition, charge integration and bank service begin? | [AOL3 entry points and return boundaries](./entry-points.md) |
| How does selected air drive the four-valve cycle and shaft? | [AOL3 conditional plant and timing feedback](./charge.md#four-valve-reference-cycle-and-shaft) |
| Where does bank 1 code resume after the data tables? | [Interrupt dispatch](./technical-notes.md#interrupt-dispatch) |
| How can I check the results? | [Image, source revision and trace procedure](./sources.md) |

These notes do not change the shared ledger. Neither image has a complete hardware definition here.
