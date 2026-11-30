# Wanted: Scorpio / Granada Cosworth 2.9 24V images

Hunt of 2026-11-25 for public binary images of the two Cosworth 2.9 24V engines: BOA (EEC-IV 8061, EMA-100) and BOB (EEC-V 8065). It also covers related European V6 and Cologne 2.9 12V codes as secondary finds.

**Update 2026-11-30: the owner supplied 1GAA and BABY (BOA) and EXIT (BOB, ABAR0).** They are filed as GTAS4, 7af4e252 and ABAR0 ([MANIFEST.md](./MANIFEST.md), 2026-11-30 update). 1GAB, the ABAT0 reflash and every other BOB catch code below are still wanted.

**Result of the 2026-11-25 hunt: no public BOA or BOB image was found.** No image was added to the library. Every European V6 image found sits behind a forum login. The searches did turn up new identity facts for BOB, listed below and added to [strategy-catalog.md](../strategy-catalog.md) (BOB section).

Labels: FACT (a source states it, cited; no bytes of a BOA or BOB image were read), INFERENCE (reason given), UNKNOWN.

## Strategies and catch codes

### BOA (EEC-IV, EMA-100, 1991-93/94)

| Catch | Part | Strategy | Label and source |
|---|---|---|---|
| 1GAA | 91GB-12A650-AA | GTAS4 | FACT: sailorbob, 'It uses the GTAS4 strategy.' (eectuning t=17477, already in the repo). t=21282: 'my strategy works the same as the GTAS4 and GTAS6 strategy'. |
| 1GAB | 91GB-12A650-AB | UNKNOWN | GTAS4/GTAS6 family is INFERENCE (same module family and engine) |
| BABY | 91GB-12A650-AC | UNKNOWN | as 1GAB |

- The xanthe EEC-IV list gives all three rows as 'EMA-100 \| Scorpio Cosworth \| 2.9 \| 91-93', with the software column '#####' (blank). FACT. The live URL in the repo (`https://xanthe.cc/?lang=en&a=09`) now serves an unrelated home page. The Wayback capture `20260312044215` of `?lang=fi&a=09` still holds the list and agrees with the repo's rows.
- The ATP parts list [ATP] gives the same three BOA rows (EEC IV EMA-100, 91-93): '91GB-12A650-AA 1GAA', '91GB-12A650-AC BABY', and a 1GAB row whose OE Ref reads '91GB-12A650-AA 1GAB' and VM Ref '91GB-12A650-AB 1GAB'. FACT that the list says so. That this row is where the 1GAB AA/AB conflict comes from is INFERENCE (the ATC list in 1GAB sources S1 carries the same pairing).
- eectuning t=21283 body recovered: the 1GAA tuner works in TwEECer CalEdit with spark tables 'FN901, FN904A' and normalisers 'FN070' (RPM) and 'FN071' (load). FACT that the post says so. It follows that a TwEECer-side 1GAA definition of some form existed (INFERENCE), but none is public.

### BOB (EEC-V, 1995-98)

| Item | Value | Label and source |
|---|---|---|
| EXIT -> ABAR0 | decipha, reading the posted EXIT images: 'EXIT1 is ABAR0 / EXIT2 is ABAT0 / RUTH is ATAFF'. Owner: '1995 "EXIT" ABARO strategy'; 'The strategies are EXIT = ABARO and RUTH = ATAFF' | FACT that the sources say so [ET20345][ET20343]. This closes the catalogue's earlier 'No source links EXIT … to ABAR0' |
| ABAT0 | sailorbob: 'The EXIT no 2 ecu has been reflashed with the FILM calibration which uses the ABAT0 strategy'. It matches the repo's fordscorpio pcmupdate.htm WDS reflash ABAR0AC (95GBHD) -> ABAT0VX (95GB-12A650-HG) | FACT that the source says so. ABAT0 is a reflash, not EXIT's stock code |
| FILM -> ABAT0 | sailorbob (above), and, asked whether he meant FIRM: 'I meant FILM, the FIRM calibration is from a 1.3l Fiesta' | FACT that sailorbob says so [ET20345] |
| FILM = HG | parts list: '95GB-12A650-HG FILM' [ATP]; the fordscorpio Advice thread's opening poster (reply #10, no source given): '95GB-12A650-HG = FILM' [FSF] | FACT that the list and the post say so. That ABAT0VX (part HG) is the same FILM file is INFERENCE (join through part HG) |
| ABAR0G6 | an ELM327 module read of a 1995.25 MY Granada/Scorpio 2.9 24V: 'Part number: 95GBHC / Strategy : ABAR0G6 / Copyright Ford Motor Co. 1994' | FACT [FSOBD]. The two ABAR0 files are separate facts: ABAR0AC (95GBHD) and ABAR0G6 (95GBHC) |
| HC / HD | parts list: '95GB-12A650-HC EXIT' (94-95, MLE-221) and '95GB-12A650-HD EXAM' (95-95, MLE-221). The forum administrator's 'possibly … HC = EXIT, HD = EXAM etc' is read off this same list, which he links | FACT that the list says so [ATP][FSCC]. One source, not two. The list has errors elsewhere (one 1GAB row with part AA), so a single row is not settled |
| EXAM | 'your EXAM is deffo a BOB ECU' (reply #19) | FACT that the post says so [FSF]. Strategy: ABAR0AC is INFERENCE (EXAM = HD [ATP] joined with ABAR0AC = 95GBHD [EVT]) |
| EACH, EVER | parts list: '95GB-12A650-HE EACH' and '95GB-12A650-HF EVER', both 'Scorpio Cosworth Automatic V6 24v', 95-95, MLE 221/221A [ATP]. Forum: '95GB-12A650-HE = EACH', '-HF = EVER' (reply #10); reply #9: 'Never heard of a EVER on a scorpio'; reply #19: 'the EVER is still in doubt' [FSF] | FACT that the list and the posts say so. EVER's BOB status is a CONFLICT (the list says Cosworth, the forum doubts it) |
| TACK | one owner's 1998 spare BOB unit, separate PATS module [FSF]; parts list: '98GB-12A650-EA TACK', 98-99, MLE-221/221A [ATP] | FACT that the post and the list say so; strategy UNKNOWN |
| Year of EXIT | one owner: EXIT '1996' [FSF]; another owner: 'a 1995 "EXIT" ABARO strategy' ECU [ET20343]; parts list: '94-95' [ATP] | CONFLICT (94-95, 1995, 1996), not resolved |
| Hardware | 'MLE221 on the EXITs' (owner), FoCOM 'EEC-V,MLE-221A' 1995-1996, and the parts list 'Ford EEC V MLE-221' for EXIT | FACT [ET20345][FOC-S][ATP] |
| Layout | 'The EXIT ecu is a 2 bank ecu (112k)'; 'The first 0x2000 of each bank is null data'. Read recipe: 'chip' 000000-03FFFF, 'buffer' 012000-02FFFF, then 'subtract the 0x2000 of junk at 0xE000'. 'The Ford filename and module part number are in there' | FACT that sailorbob says so; no image read |
| Transmission | 'the V6 Cosworth's own "EXIT" ECU is Auto Trans only' | FACT that the owner says so [ET20343] |

Source ids in brackets are those of the catalogue's source table (`tools/strategy-catalog/sources.py`).

### Secondary

| Code | What | Label and source |
|---|---|---|
| RUTH (ATAFF) | the owner calls it a '1997 "RUTH" Mondeo V6 Manual Trans ECU' and a '2.5 litre V6 Duratec Manual Mondeo "RUTH" ECU'; hardware 'MLF427'; 'internal coil drivers, (no EDIS module)'; external PATS module | FACT that the owner says so [ET20343][ET20345]. Not a Scorpio strategy. Whether the repo's `ATAFF/roms/RUTH.bin` (from eecforum) is one of these reads is UNKNOWN, so its group file still says 'engine unknown' |
| 0GHB, 8BLB | Scorpio 2.9 12V Cologne auto (90GB-12A650-HB); the poster runs 88BB-12A650-LB (8BLB); 'TFI-ignition' | FACT that the poster says so (eectuning t=20784). No image posted |
| 8GHC, 8GHB | US Merkur Scorpio 88GB-12A650-HC / -HB | FACT that the poster says so (eectuning t=16589). No image posted |
| 7GYA | Moates chart: 'Unknown \| 7GYA \| Scorpio \| 2.9L' | already in the repo [MC] |
| 0GBA, 0GGA, 0GHB | xanthe Sierra/Scorpio 2.9 rows | already in the repo [XA] |

## Files found that are not targets

- **tunerpro forum t=3325** ('Ford (EU) Zetec - GSAZ1 - GSBA0 *Def*', https://tunerpro.net/forum/viewtopic.php?t=3325, post of 2014-09-18): a Spanish owner of a '92 Ford Sierra DOHC' links a Dropbox zip, https://www.dropbox.com/scl/fi/hhl0ms8mx871tea67m7ns/allifound.zip?rlkey=3d4mmri5vyasu042esp3trzu7&dl=0. It downloads with `dl=1` and no login. Zip: 74306 B, sha256 `302081dda7f59869e58debb910d88ad75c4835d9c50c4ec00af9549ee0adf715`, all files dated 2014-09-20.
  - `8BAB.bin`: 32768 B, sha256 `d64a1badfabbae10e9de47b974c8cad44c0aef85e46482c0f909a15c8d276e99`.
  - `8BAC.bin`: 32768 B, sha256 `e2cbb3d13f30bb3aa237e94309b27fc923004e3a1c72083689d0048cf5e72662`.
  - `2GGA.bin`: byte-identical to `8BAC.bin` (same sha256). So the real 2GGA image was not obtained. Later replies in the thread ask 'Can you reupload 2GGA.BIN?' (FACT), so the real file was probably lost (INFERENCE).
  - `8BAC.xdf`: 139050 B, sha256 `e22fc55bc558ec6bac565df66980a00ffaec86e3005b3ac556321958fc6b3562`. A partial hand-found definition with Spanish notes and no checksum block.

  The xanthe list gives 8BAB and 8BAC as 88BB-12A650-AB/-AC, EFI-SD130, 'Sierra/Scorpio 2.0 DOHC 88-90' (FACT, [research/05-hardware-io/boards/eec-iv/hardware-codes.tsv](../../05-hardware-io/boards/eec-iv/hardware-codes.tsv)). They are not BOA, BOB or Cologne, so they were not added here. They are **public intake candidates for a later step** (I4 2.0 DOHC, 8061).
- **eecanalyzer.net** download 'GHAJ0 Read Only.cry' (57280 B, sha256 `7ec5ca2872cdd25ef5fb0199454c2b7018c3ce66824b61c8e63b1a7afe16a5d6`): an encrypted Binary Editor definition for GHAJ0 (Escort Cosworth I4). Not an image; not decrypted. It adds nothing about BOA or BOB.

## Where dumps were looked for

| Place | Query or page | Result |
|---|---|---|
| eectuning.org | guest search for 1GAA, GTAS4, GTAS6, BABY, scorpio, granada, cosworth, 24v, BOB, EMA-100, EXIT, ABAR0, ABAT0, FILM, TACK, RUTH, URAL, MLE221, Dave2302, sailorbob+cosworth, 7GYA | Search is rate-limited for guests ('Sorry but you cannot use search at this time', flood control); some queries got through, others not (0GHB, BOA, ABAR0/ABAT0 in some forms, scorpio by author). Not a negative |
| eectuning.org | t=17477, t=21282, t=21283 (1GAA) | no attachments visible to guests |
| eectuning.org | t=20345 'Problem reading bin from ECU' (+ &start=30) | EXIT and RUTH reads attached, **login-gated** ('You do not have the required permissions to view the files attached') |
| eectuning.org | t=20334, t=20343, t=20430 ('Creating 2 European Def Files From Scratch'), t=20784, t=16589 | facts above; no public file |
| fordscorpio.co.uk | YaBB Advice num=1311583536 (and the threads it links: 1285441192, 1312995343, 1313414384, OT 1318842946), Advice num=1359587243, Problems num=1428749017, site pages 24valve, eecv, pcmupdate, links | catch codes above; no image. The 'other thread' that settled EXAM as BOB was not found |
| passionford.com | t=416832 'scorpio cosworth lumps'; 423380 and 475000 (a BOA TwEECer tuner) | no file. Post 14: 'there's a group of people in the UK who have unlocked the EEC-V ecu … except for the TACK one' (group not named) |
| tunerpro.net forum | searches cosworth, granada, scorpio; t=3325 | only the out-of-scope Sierra 2.0 zip above |
| tunerpro.net / www.tunerpro.net `downloadBinDefs.htm` | definitions page | domain-parking page on 2026-11-25. Unreadable, not a negative |
| EFIDynoTuning forum | 'Euro & Aussie Tuning', 'PCM / ECU / EEC Tuning' and A1C board pages; guest search is refused ('Sorry but you are not permitted to use the search system') | no BOA, BOB or Cologne topic seen in the pages browsed |
| CoreTuning | StrategyList.csv, downloads page | no Scorpio, Granada, Cosworth, GTAS, ABAR or ABAT row |
| EEC Analyzer | free downloads, strategy list | none for these strategies (only the GHAJ0 `.cry` above) |
| Moates | Strategies-to-Bins chart (.xls, Wayback 20180820113057), strategies-supported page | only '7GYA \| Scorpio \| 2.9L'; no GTAS/ABAR/ABAT |
| TwEECer | Wayback of tweecer.com (2002 'supported' page; CalEdit OEM bin list) | supported list: A9L, A9M, A9S, ZA0, LHBL0 only; OEM bins all US |
| GitHub | code and repo search: GTAS4, GTAS6, ABAR0, ABAT0, 91GB-12A650, 95GB-12A650, EMA-100, 1GAA, Scorpio/Cosworth/Granada with xdf/bin/def, 8061, 8065, eec-iv, eec-v, tunerpro xdf; trees of dantob/aus-eec, tvrfan/EEC-IV-disassembler, cprhodin/eec-dis, jsa2340/EEC-IV-and-EEC-V-Test-Bins | no BOA, BOB or Cologne image |
| xanthe.cc | live list URL and Wayback | live URL dead (unrelated home page); Wayback list read |
| obdtester FoCOM | Scorpio and Mondeo lists | hardware rows only |
| fordmods.com | ECU catch codes t30186 | server returned a phpBB SQL error ('No space left on device'). Recheck later (mostly Australian codes) |
| ford-board.de | Cosworth BOA thread (1GAB sources S7) | spare 1GAB/BABY modules in hobbyist hands: hardware, not dumps |
| atcdrivetrain.co.uk | Scorpio petrol ECU list (1GAA sources S1), to check the HC/HD suffixes | the live site blocked an automated fetch (security service); respected, not retried |
| atpelectronics.co.uk (Wayback) | the Scorpio petrol ECU list the fordscorpio administrator links [FSCC]; same URL path and XEF part numbers as the ATC list (INFERENCE: the same list) | capture 20210417060306 read [ATP]: HC = EXIT, HD = EXAM, HE = EACH, HF = EVER, HG = FILM, TACK = 98GB-12A650-EA. Captures 20160930081429 and 20161101030908 not read |
| Not visited | digital-kaos, mhhauto, ecuconnections, paid ecu-file marketplaces | login-only or piracy-adjacent, out of the rules |

## Best leads

1. **eectuning t=20345** (https://eectuning.org/forums/viewtopic.php?t=20345). It holds 256 KB J3 reads of two EXIT modules (EXIT1 stock ABAR0, EXIT2 the ABAT0/FILM reflash; decipha read both) and three RUTH reads. On 2012-12-27 the owner attached the 112k files a friend cut 'from the 256k files' ('these 112k 2 bank bins'; count UNKNOWN, attachments login-gated); sailorbob answered 'They look OK' (2013-01-12). Which EXIT unit(s) those files come from is UNKNOWN; t=20430 later speaks of '2 decent uncorrupted bin files … from the RUTH and EXIT ECU's'. Login-gated. The thread is live: a member asked for the bins on 2026-11-19, and sailorbob replied 'RUTH attached' on 2026-11-20. A registered member could ask there for the EXIT (ABAR0) file.
2. **sailorbob** (GTAS4 and ABAR0/ABAT0 reader) and the 1GAA TwEECer tuner of t=21282/21283: ask whether a 1GAA bin or a GTAS definition is public.
3. **TwEECer RT installer** on Wayback (http://web.archive.org/web/20160414095700/http://www.tweecer.com/dl/RT1322506.exe). Whether it holds a 1GAA/GTAS definition or sample bin is UNKNOWN, and no page claims it does. It is an executable: at most a static, unpack-only look, never run.
4. **FILM file name.** FILM -> ABAT0 is stated by sailorbob [ET20345] and FILM = HG by a parts list [ATP]; that the file is ABAT0VX joins through part HG (INFERENCE). Since the parts list has errors, a FILM-labelled module photo or a WDS/IDS calibration list that pairs the catch code with the file name would confirm it first-hand.
5. **The fordscorpio 'other thread'** that settled EXAM as BOB probably lists more owners' codes.
6. **passionford t=416832** 'UK group' that unlocked EEC-V (not named). The poster's signature links http://www.dehubbertjes.nl (not fetched).
7. **fordmods t30186**: recheck once the server works.
8. **eectuning t=20345 page 2**: on 2026-11-19 member jsa wrote 'I have URAL but not RUTH.' (nothing attached to that post). What URAL is (engine, strategy) is UNKNOWN. The handle matches the jsa2340 GitHub test-bins repo searched above (INFERENCE: same person); that repo's tree holds only a README and 'SF-R+100 Test.zip' (not opened), no URAL file name.
