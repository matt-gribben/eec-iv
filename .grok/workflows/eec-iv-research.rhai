let meta = #{
    name: "eec-iv-research",
    description: "Compile deep technical research on Ford EEC-IV, 8061/8065/8096, calibrations (1GAA/1GAB/BABY), diagnostics, and emulator-relevant material into a structured research tree",
    when_to_use: "When building or refreshing the EEC-IV research corpus for diagnostics or 8061/8065 emulator work",
    phases: [
        #{ title: "Scaffold", detail: "Create research directory tree and README index stubs" },
        #{ title: "Discover", detail: "Inventory existing files and known public source lists" },
        #{ title: "Deep research", detail: "Parallel topic researchers write primary technical notes" },
        #{ title: "ROMs and calibrations", detail: "Locate, document, and download calibration dumps where possible" },
        #{ title: "Cross-reference", detail: "Link topics, resolve conflicts, build cross-ref index" },
        #{ title: "Gap fill", detail: "Second-pass research on missing or thin areas" },
        #{ title: "Package", detail: "Master index, source catalog, emulator readiness report" },
    ],
};

// ---------------------------------------------------------------------------
// Schemas
// ---------------------------------------------------------------------------

let summary_schema = #{
    "type": "object",
    "required": ["status", "summary", "files_written"],
    "properties": #{
        "status": #{ "type": "string", "enum": ["done", "partial", "blocked"] },
        "summary": #{ "type": "string" },
        "files_written": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 80 },
        "key_findings": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 30 },
        "open_questions": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 20 },
        "sources": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 40 },
    },
};

let inventory_schema = #{
    "type": "object",
    "required": ["existing_paths", "empty_or_thin", "recommended_focus"],
    "properties": #{
        "existing_paths": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 200 },
        "empty_or_thin": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 50 },
        "recommended_focus": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 20 },
        "notes": #{ "type": "string" },
    },
};

let rom_schema = #{
    "type": "object",
    "required": ["status", "summary", "calibrations"],
    "properties": #{
        "status": #{ "type": "string", "enum": ["done", "partial", "blocked"] },
        "summary": #{ "type": "string" },
        "calibrations": #{
            "type": "array",
            "maxItems": 20,
            "items": #{
                "type": "object",
                "required": ["id", "found", "notes"],
                "properties": #{
                    "id": #{ "type": "string" },
                    "found": #{ "type": "boolean" },
                    "download_path": #{ "type": "string" },
                    "source_url": #{ "type": "string" },
                    "size_bytes": #{ "type": "string" },
                    "checksum_sha256": #{ "type": "string" },
                    "notes": #{ "type": "string" },
                },
            },
        },
        "files_written": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 40 },
        "failed_downloads": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 20 },
    },
};

let gap_schema = #{
    "type": "object",
    "required": ["gaps"],
    "properties": #{
        "gaps": #{
            "type": "array",
            "maxItems": 12,
            "items": #{
                "type": "object",
                "required": ["area", "why_important", "search_hints"],
                "properties": #{
                    "area": #{ "type": "string" },
                    "why_important": #{ "type": "string" },
                    "search_hints": #{ "type": "string" },
                    "priority": #{ "type": "string", "enum": ["critical", "high", "medium"] },
                },
            },
        },
        "notes": #{ "type": "string" },
    },
};

let package_schema = #{
    "type": "object",
    "required": ["status", "summary", "master_index_path", "emulator_readiness"],
    "properties": #{
        "status": #{ "type": "string", "enum": ["done", "partial", "blocked"] },
        "summary": #{ "type": "string" },
        "master_index_path": #{ "type": "string" },
        "emulator_readiness": #{ "type": "string" },
        "files_written": #{ "type": "array", "items": #{ "type": "string" }, "maxItems": 40 },
        "stats": #{ "type": "string" },
    },
};

// ---------------------------------------------------------------------------
// Args
// ---------------------------------------------------------------------------

let root = "research";
if args != () && args.root != () {
    let r = args.root;
    if type_of(r) == "string" {
        r.trim();
        if r != "" {
            root = r;
        }
    }
}

let depth = "deep";
if args != () && args.depth != () {
    let d = args.depth;
    if type_of(d) == "string" {
        d.trim();
        if d == "standard" || d == "deep" {
            depth = d;
        }
    }
}

let skip_rom_download = false;
if args != () && args.skip_rom_download != () {
    if args.skip_rom_download == true {
        skip_rom_download = true;
    }
}

// Fixed topic list for deterministic fan-out (script-owned scope, not agent-discovered).
let research_topics = [
    #{
        id: "eec-iv-architecture",
        dir: "01-eec-iv-system",
        title: "Ford EEC-IV system architecture",
        focus: "Overall EEC-IV engine management architecture: modules, power stages, sensors/actuators, bus topology, strategy vs calibration separation, processor variants (8061 vs 8065), memory types (ROM/EPROM/EEPROM/KE-memory), keep-alive memory, watchdog, and how production vehicles used the system. Cross-link to chip and calibration notes.",
    },
    #{
        id: "intel-8061",
        dir: "02-processors/8061",
        title: "Intel 8061 (MCS-96 family / EEC-IV CPU)",
        focus: "Deep technical reference for the Intel 8061 as used in Ford EEC-IV: die/package, pinout where known, register file, SFRs, interrupt model, timers, HSI/HSO, A/D, serial I/O, memory addressing modes, bus cycles, wait states, reset/boot behavior. Emphasize facts useful for writing an instruction-accurate emulator.",
    },
    #{
        id: "intel-8065",
        dir: "02-processors/8065",
        title: "Intel 8065 / later EEC-IV processors",
        focus: "Intel 8065 and related later EEC-IV CPUs: differences from 8061, expanded features, memory model changes, pin/package differences, known errata. Document what an emulator must implement beyond 8061.",
    },
    #{
        id: "intel-8096",
        dir: "02-processors/8096",
        title: "Intel 8096 MCS-96 family (context)",
        focus: "MCS-96 / 8096 family context that informs 8061/8065 understanding: architecture manuals, instruction set ancestry, publicly documented MCS-96 behavior that transfers to Ford's custom parts. Clearly mark which facts are generic MCS-96 vs Ford-specific.",
    },
    #{
        id: "isa-assembly",
        dir: "03-instruction-set",
        title: "8061/8065 instruction set and assembly language",
        focus: "Complete as possible instruction set architecture notes: opcodes, addressing modes, flags, timing, pseudo-ops used by Ford tools, known disassembler conventions (EEC Analyzer, Binary Editor, TunerPro XDF communities), assembly idioms in EEC-IV strategies. Prefer tables and concrete examples. Emulator-critical: interrupt entry, stack, register windows if any, multiply/divide, bit ops.",
    },
    #{
        id: "memory-map",
        dir: "04-memory-map",
        title: "EEC-IV memory map and hardware registers",
        focus: "Memory maps for typical EEC-IV units: ROM/strategy regions, calibration regions, RAM, I/O ports, special function registers, battery-backed RAM, flash/EEPROM on later units. Document known addresses for PAT, spark, fuel, injector tables where public. Note variation across calibrations.",
    },
    #{
        id: "hardware-io",
        dir: "05-hardware-io",
        title: "Sensors, actuators, and I/O hardware",
        focus: "EEC-IV I/O: injector drivers, EDIS/TFI ignition, MAF/MAP, TPS, ECT, ACT/IAT, O2, ISC/IAC, EGR, fuel pump relay, VSS, transmission interfaces. Signal characteristics and how strategy code typically samples/controls them. Useful for both diagnostics and emulator peripheral models.",
    },
    #{
        id: "diagnostics",
        dir: "06-diagnostics",
        title: "EEC-IV diagnostics and self-test",
        focus: "KOEO/KOER self-test, continuous codes, code lists, STI/STO pins, STAR tester / OBD-I procedures, Ford service manual diagnostic flow, common failure modes, adaptive learning, KAM clear. Practical diagnostic procedures cross-linked to hardware and strategy behavior.",
    },
    #{
        id: "tools-community",
        dir: "07-tools-and-community",
        title: "Tools, reverse-engineering, and community knowledge",
        focus: "Document public tools and knowledge bases: Binary Editor, EEC Analyzer, TunerPro, Ford EEC Tuning community, EEC-IV technical PDFs, strategy definition files, XDFs, disassembly projects, GitHub repos, forum archives. Capture URLs, what each provides, and licensing/usage notes for research.",
    },
    #{
        id: "emulator-design",
        dir: "08-emulator-notes",
        title: "Emulator design notes for 8061/8065 EEC-IV dumps",
        focus: "Synthesize emulator requirements: CPU core, cycle accuracy needs, peripherals to stub vs fully model, boot/reset, ROM load format, how genuine dumps are structured, debugging hooks, test strategy (golden traces if any). List unknowns that block a working emulator. Do NOT implement code; research and specify only.",
    },
];

// ---------------------------------------------------------------------------
// Phase 1 — Scaffold
// ---------------------------------------------------------------------------
phase("Scaffold");
log("Scaffolding research tree under " + root + " (depth=" + depth + ")");

let scaffold_prompt = "";
scaffold_prompt += "You are scaffolding a research corpus for Ford EEC-IV reverse engineering and emulator work.\n\n";
scaffold_prompt += "ROOT: " + root + " (relative to workspace repo root).\n\n";
scaffold_prompt += "TASK: Create a clean, sensible directory structure with stub README.md files.\n";
scaffold_prompt += "Use file tools (write/search_replace). Shell only for mkdir if needed — prefer write which creates parents.\n";
scaffold_prompt += "Do NOT invent technical content yet — stubs only (1-3 sentences describing purpose of each folder).\n\n";
scaffold_prompt += "Create exactly this structure (paths relative to workspace):\n";
scaffold_prompt += root + "/README.md  — master overview: purpose (diagnostics + 8061/8065 emulator), how to navigate, status\n";
scaffold_prompt += root + "/00-index/README.md\n";
scaffold_prompt += root + "/00-index/SOURCE-CATALOG.md  (stub table headers)\n";
scaffold_prompt += root + "/00-index/GLOSSARY.md  (stub)\n";
scaffold_prompt += root + "/00-index/CROSS-REFERENCE.md  (stub)\n";
scaffold_prompt += root + "/01-eec-iv-system/README.md\n";
scaffold_prompt += root + "/02-processors/README.md\n";
scaffold_prompt += root + "/02-processors/8061/README.md\n";
scaffold_prompt += root + "/02-processors/8065/README.md\n";
scaffold_prompt += root + "/02-processors/8096/README.md\n";
scaffold_prompt += root + "/03-instruction-set/README.md\n";
scaffold_prompt += root + "/04-memory-map/README.md\n";
scaffold_prompt += root + "/05-hardware-io/README.md\n";
scaffold_prompt += root + "/06-diagnostics/README.md\n";
scaffold_prompt += root + "/07-tools-and-community/README.md\n";
scaffold_prompt += root + "/08-emulator-notes/README.md\n";
scaffold_prompt += root + "/09-calibrations/README.md\n";
scaffold_prompt += root + "/09-calibrations/1GAA/README.md\n";
scaffold_prompt += root + "/09-calibrations/1GAB/README.md\n";
scaffold_prompt += root + "/09-calibrations/BABY/README.md\n";
scaffold_prompt += root + "/09-calibrations/roms/README.md  (explain dumps go here; checksums manifest)\n";
scaffold_prompt += root + "/09-calibrations/roms/MANIFEST.md  (table: id, filename, sha256, source, notes)\n";
scaffold_prompt += root + "/10-sources/README.md  (raw PDFs, saved HTML, bib notes)\n";
scaffold_prompt += root + "/10-sources/bibliography.md  (stub)\n\n";
scaffold_prompt += "Each stub README should include: Title, Purpose, Key questions this area answers, Related folders.\n";
scaffold_prompt += "Return files_written as the list of paths created.\n";

let r_scaffold = agent(scaffold_prompt, #{
    label: "scaffold",
    capability_mode: "all",
    output_schema: summary_schema,
});

if r_scaffold == () || !r_scaffold.success {
    pause("infra", "Scaffold agent failed — inspect and resume.");
}
log("Scaffold: " + r_scaffold.output.status + " — " + r_scaffold.output.summary);

// ---------------------------------------------------------------------------
// Phase 2 — Discover existing material
// ---------------------------------------------------------------------------
phase("Discover");
log("Inventory existing research files under " + root);

let discover_prompt = "";
discover_prompt += "Inventory everything already present under " + root + " and any other EEC-related files in the workspace.\n\n";
discover_prompt += "Use list_dir, grep, and read_file (read-only inspection). Shell ls/find is OK for inventory.\n";
discover_prompt += "Do NOT modify files.\n\n";
discover_prompt += "Return:\n";
discover_prompt += "- existing_paths: all meaningful files found (not empty dirs)\n";
discover_prompt += "- empty_or_thin: paths that are stubs or lack substance\n";
discover_prompt += "- recommended_focus: top areas that need the deepest research next\n";
discover_prompt += "Be concrete with paths.\n";

let r_discover = agent(discover_prompt, #{
    label: "discover",
    capability_mode: "read-only",
    output_schema: inventory_schema,
});

let existing_note = "no prior inventory";
if r_discover != () && r_discover.success {
    existing_note = "Inventory complete. Thin areas: ";
    if r_discover.output.empty_or_thin != () {
        let i = 0;
        for t in r_discover.output.empty_or_thin {
            if i < 8 {
                if i > 0 {
                    existing_note += "; ";
                }
                existing_note += t;
            }
            i += 1;
        }
    }
    log(existing_note);
} else {
    log("Discover agent failed or empty — continuing with full research pass");
}

// ---------------------------------------------------------------------------
// Phase 3 — Deep parallel research
// ---------------------------------------------------------------------------
phase("Deep research");
log("Launching " + research_topics.len().to_string() + " parallel topic researchers (depth=" + depth + ")");

let topic_jobs = [];
for t in research_topics {
    let p = "";
    p += "You are a deep technical researcher compiling primary source material for a Ford EEC-IV research corpus.\n";
    p += "GOAL: diagnostics and eventually building a 8061/8065 emulator that can run genuine Ford EEC-IV ROM dumps.\n\n";
    p += "TOPIC ID: " + t.id + "\n";
    p += "TITLE: " + t.title + "\n";
    p += "OUTPUT DIR: " + root + "/" + t.dir + "/\n";
    p += "FOCUS: " + t.focus + "\n";
    p += "DEPTH: " + depth + "\n\n";
    p += "MANDATORY RESEARCH METHOD:\n";
    p += "1. Use web_search extensively (multiple query variants, site: operators for forums, manuals, datasheets).\n";
    p += "2. Use open_page / web_fetch / open_page_with_find to read primary pages — do not stop at search snippets.\n";
    p += "3. Use x_keyword_search / x_semantic_search if relevant enthusiast posts surface.\n";
    p += "4. Prefer primary/technical sources: Intel MCS-96 manuals, Ford service literature, strategy docs, disassembly writeups, chip datasheets, peer-reviewed or long-form RE blogs.\n";
    p += "5. Download or save important public PDFs/text into " + root + "/10-sources/ when tools allow (note URL + date + what it contains).\n";
    p += "6. Write durable markdown notes under your OUTPUT DIR — not just a chat answer.\n\n";
    p += "OUTPUT FILES (create all that apply):\n";
    p += "- " + root + "/" + t.dir + "/README.md  — overview + navigation of this topic\n";
    p += "- " + root + "/" + t.dir + "/technical-notes.md  — deep technical body (main deliverable)\n";
    p += "- " + root + "/" + t.dir + "/tables.md  — any opcode tables, pinouts, memory maps, register lists\n";
    p += "- " + root + "/" + t.dir + "/sources.md  — bibliography with URLs, titles, access date, reliability notes\n";
    p += "- " + root + "/" + t.dir + "/open-questions.md  — unknowns, conflicting claims, what to verify next\n";
    p += "- Additional topic-specific files if warranted (e.g. interrupt-vector.md, pinout.md)\n\n";
    p += "QUALITY RULES:\n";
    p += "- Separate FACT (cited) from INFERENCE (labeled) from UNKNOWN (labeled).\n";
    p += "- When sources conflict, present both and state which is more credible and why.\n";
    p += "- Cross-link relative paths to sibling research dirs where relevant (e.g. ../02-processors/8061/).\n";
    p += "- Use precise terminology: strategy vs calibration, KAM, KOEO/KOER, HSI/HSO, PAT, etc.\n";
    p += "- For emulator relevance, call out cycle timing, undefined behavior, and I/O side effects.\n";
    p += "- Do NOT invent datasheet numbers. If you cannot find a value, mark UNKNOWN and note search attempts.\n";
    p += "- Prefer depth: fewer topics covered thoroughly beats shallow skim.\n";
    if depth == "deep" {
        p += "- DEEP mode: aim for long technical-notes.md (substantial sections, tables, multi-source synthesis).\n";
        p += "- Run at least 8–15 distinct web searches and open multiple primary pages before writing.\n";
    } else {
        p += "- STANDARD mode: solid overview + key tables + sources; still verify with tools, not memory alone.\n";
    }
    p += "\nReturn status, summary, files_written, key_findings, open_questions, sources.\n";

    topic_jobs.push(#{
        prompt: p,
        label: "research:" + t.id,
        capability_mode: "all",
        output_schema: summary_schema,
    });
}

let topic_results = parallel(topic_jobs);

let topics_ok = 0;
let topics_fail = 0;
let all_open_q = [];
let i = 0;
for r in topic_results {
    let tid = research_topics[i].id;
    if r != () && r.success {
        topics_ok += 1;
        log("OK " + tid + ": " + r.output.status);
        if r.output.open_questions != () {
            for q in r.output.open_questions {
                all_open_q.push(tid + ": " + q);
            }
        }
    } else {
        topics_fail += 1;
        log("FAIL " + tid);
    }
    i += 1;
}
log("Deep research: " + topics_ok.to_string() + " ok, " + topics_fail.to_string() + " failed");

// ---------------------------------------------------------------------------
// Phase 4 — ROMs and calibrations
// ---------------------------------------------------------------------------
phase("ROMs and calibrations");
log("Research calibrations 1GAA, 1GAB, BABY; download dumps where possible");

let rom_prompt = "";
rom_prompt += "You are compiling Ford EEC-IV calibration / ROM research for emulator and diagnostics work.\n\n";
rom_prompt += "ROOT: " + root + "\n";
rom_prompt += "TARGET CALIBRATIONS (priority): 1GAA, 1GAB, BABY\n";
rom_prompt += "Also document closely related or commonly confused IDs if they appear in sources.\n\n";
rom_prompt += "TASKS:\n";
rom_prompt += "1. Research what each calibration ID means (vehicle applications, strategy base, processor, fuel system, year/market).\n";
rom_prompt += "2. Find public dump locations (forums, GitHub, EEC archives, enthusiast mirrors). Record exact URLs.\n";
rom_prompt += "3. ";
if skip_rom_download {
    rom_prompt += "DO NOT download binary dumps (skip_rom_download=true). Document URLs and how to obtain them only.\n";
} else {
    rom_prompt += "DOWNLOAD binary dumps into " + root + "/09-calibrations/roms/ when legally shared public dumps exist.\n";
    rom_prompt += "   - Use curl/wget via shell only for direct public file URLs.\n";
    rom_prompt += "   - Prefer well-known community archives; avoid shady paywalls.\n";
    rom_prompt += "   - After download: record file size, sha256 (shasum -a 256), original filename, source URL.\n";
    rom_prompt += "   - Update " + root + "/09-calibrations/roms/MANIFEST.md\n";
    rom_prompt += "   - If download fails, document the failure reason — do not claim success.\n";
}
rom_prompt += "4. Write detailed notes:\n";
rom_prompt += "   - " + root + "/09-calibrations/README.md  (index of all calibrations researched)\n";
rom_prompt += "   - " + root + "/09-calibrations/1GAA/technical-notes.md (+ README, sources.md)\n";
rom_prompt += "   - " + root + "/09-calibrations/1GAB/technical-notes.md (+ README, sources.md)\n";
rom_prompt += "   - " + root + "/09-calibrations/BABY/technical-notes.md (+ README, sources.md)\n";
rom_prompt += "   - " + root + "/09-calibrations/rom-format.md  — binary layout, bank/strategy/cal split, checksum algorithms if known\n";
rom_prompt += "   - " + root + "/09-calibrations/comparison.md  — side-by-side of 1GAA vs 1GAB vs BABY\n\n";
rom_prompt += "5. Document dump formats used by tools (raw bin, moates, BE, etc.) and what an emulator loader needs.\n";
rom_prompt += "6. Cross-link to " + root + "/03-instruction-set/ and " + root + "/04-memory-map/ and " + root + "/08-emulator-notes/.\n\n";
rom_prompt += "Use web_search + open_page extensively. Cite URLs in sources.md files.\n";
rom_prompt += "Mark FACT vs UNKNOWN. Never invent checksums or sizes for files you did not obtain.\n";
rom_prompt += "Return calibrations array with found/download_path/source_url/checksum when available.\n";

let r_rom = agent(rom_prompt, #{
    label: "roms-calibrations",
    capability_mode: "all",
    output_schema: rom_schema,
});

if r_rom == () || !r_rom.success {
    log("ROM/calibration agent failed — continuing; gap-fill may recover");
} else {
    log("ROMs: " + r_rom.output.status + " — " + r_rom.output.summary);
}

// Secondary: strategy definitions / bank structure specialist
let strategy_prompt = "";
strategy_prompt += "Research Ford EEC-IV strategy structure and how calibrations (1GAA/1GAB/BABY) attach to strategies.\n";
strategy_prompt += "Write to " + root + "/09-calibrations/strategy-structure.md and update " + root + "/01-eec-iv-system/strategy-vs-calibration.md.\n";
strategy_prompt += "Cover: strategy code vs scalar/table calibration data, common bank layouts, signature/ID bytes in dumps,";
strategy_prompt += " how Binary Editor / community tools identify calibration IDs, and anything emulator loaders need.\n";
strategy_prompt += "Use web_search and open_page. Cite sources. FACT vs UNKNOWN.\n";
strategy_prompt += "ROOT: " + root + "\n";

let r_strategy = agent(strategy_prompt, #{
    label: "strategy-structure",
    capability_mode: "all",
    output_schema: summary_schema,
});

if r_strategy != () && r_strategy.success {
    log("Strategy structure: " + r_strategy.output.status);
} else {
    log("Strategy structure agent failed or empty");
}

// ---------------------------------------------------------------------------
// Phase 5 — Cross-reference
// ---------------------------------------------------------------------------
phase("Cross-reference");
log("Building cross-reference index and reconciling conflicts");

let xref_prompt = "";
xref_prompt += "You are the cross-reference editor for the EEC-IV research corpus under " + root + ".\n\n";
xref_prompt += "READ the research tree thoroughly (list_dir, read_file, grep). Do not invent unread content.\n\n";
xref_prompt += "DELIVERABLES:\n";
xref_prompt += "1. " + root + "/00-index/CROSS-REFERENCE.md\n";
xref_prompt += "   - Topic map: concepts → files\n";
xref_prompt += "   - Chip feature matrix: 8061 vs 8065 vs 8096 (what we know / unknown)\n";
xref_prompt += "   - Calibration matrix: 1GAA / 1GAB / BABY (processor, app, dump status)\n";
xref_prompt += "   - Emulator dependency graph: which docs block CPU core, which block peripherals\n";
xref_prompt += "   - Conflicting claims register (claim A vs B, sources, resolution or still open)\n\n";
xref_prompt += "2. " + root + "/00-index/GLOSSARY.md — expand with terms found across notes\n";
xref_prompt += "3. " + root + "/00-index/SOURCE-CATALOG.md — unify all sources.md entries into one catalog\n";
xref_prompt += "4. " + root + "/00-index/CONFLICTS.md — detailed conflict log if needed\n";
xref_prompt += "5. Lightly fix broken relative links in existing READMEs if you find them (minimal edits)\n\n";
xref_prompt += "Also produce gap list for the next phase: areas that are thin, missing, or blocking emulator work.\n";
xref_prompt += "Return gaps with area, why_important, search_hints, priority.\n";

// Combined: write xref files + return gaps schema — use gap_schema for structured gaps
// but also need files written. Prefer summary + gaps via a merged approach: use gap_schema
// and instruct writing files; include notes field for summary.

let r_xref = agent(xref_prompt, #{
    label: "cross-reference",
    capability_mode: "all",
    output_schema: gap_schema,
});

let gaps = [];
if r_xref != () && r_xref.success && r_xref.output.gaps != () {
    for g in r_xref.output.gaps {
        gaps.push(g);
    }
    log("Cross-ref found " + gaps.len().to_string() + " gaps for second pass");
} else {
    log("Cross-ref agent failed or returned no gaps — using default gap list");
    gaps.push(#{
        area: "8061 opcode timing and interrupt latency",
        why_important: "Required for instruction-accurate emulator",
        search_hints: "MCS-96 user manual timing tables Intel 8096 8061 EEC-IV cycle counts",
        priority: "critical",
    });
    gaps.push(#{
        area: "EEC-IV dump binary layout and checksum",
        why_important: "Loader and validation for genuine dumps",
        search_hints: "EEC-IV bin format strategy calibration checksum Binary Editor",
        priority: "critical",
    });
    gaps.push(#{
        area: "1GAA 1GAB BABY application and dump sources",
        why_important: "Named calibrations for the research goal",
        search_hints: "1GAA 1GAB BABY Ford EEC calibration dump",
        priority: "high",
    });
    gaps.push(#{
        area: "HSI/HSO and timer peripheral model",
        why_important: "Engine sync and injector timing in emulator",
        search_hints: "8061 HSI HSO high speed input output EEC-IV",
        priority: "high",
    });
}

// Cap gap-fill fan-out
let max_gaps = 8;
if depth == "standard" {
    max_gaps = 4;
}
if gaps.len() > max_gaps {
    log("Truncating gaps from " + gaps.len().to_string() + " to " + max_gaps.to_string());
    let trimmed = [];
    let gi = 0;
    for g in gaps {
        if gi < max_gaps {
            trimmed.push(g);
        }
        gi += 1;
    }
    gaps = trimmed;
}

// ---------------------------------------------------------------------------
// Phase 6 — Gap fill
// ---------------------------------------------------------------------------
phase("Gap fill");
log("Second-pass research on " + gaps.len().to_string() + " gaps");

let gap_jobs = [];
let gi2 = 0;
for g in gaps {
    let area = g.area;
    let why = g.why_important;
    let hints = g.search_hints;
    let prio = "medium";
    if g.priority != () {
        prio = g.priority;
    }

    let gp = "";
    gp += "You are filling a specific research GAP in the EEC-IV corpus under " + root + ".\n\n";
    gp += "GAP AREA: " + area + "\n";
    gp += "WHY IMPORTANT: " + why + "\n";
    gp += "PRIORITY: " + prio + "\n";
    gp += "SEARCH HINTS: " + hints + "\n\n";
    gp += "METHOD:\n";
    gp += "1. Read existing related notes under " + root + " first (grep/read_file) to avoid duplication.\n";
    gp += "2. web_search with multiple variants; open primary pages.\n";
    gp += "3. Write new findings into the most appropriate existing directory under " + root + ".\n";
    gp += "   Prefer updating technical-notes.md / tables.md / open-questions.md rather than orphan files.\n";
    gp += "4. If still unknown after real search, document attempts in open-questions.md with queries used.\n";
    gp += "5. Update " + root + "/00-index/CROSS-REFERENCE.md briefly if you add major material.\n\n";
    gp += "FACT vs INFERENCE vs UNKNOWN. Cite URLs.\n";
    gp += "Return files_written and key_findings.\n";

    let label = "gap:" + gi2.to_string();
    gap_jobs.push(#{
        prompt: gp,
        label: label,
        capability_mode: "all",
        output_schema: summary_schema,
    });
    gi2 += 1;
}

let gap_results = [];
if gap_jobs.len() > 0 {
    gap_results = parallel(gap_jobs);
}

let gaps_ok = 0;
for r in gap_results {
    if r != () && r.success {
        gaps_ok += 1;
    }
}
log("Gap fill: " + gaps_ok.to_string() + "/" + gap_jobs.len().to_string() + " succeeded");

// ---------------------------------------------------------------------------
// Phase 7 — Package
// ---------------------------------------------------------------------------
phase("Package");
log("Writing master index and emulator readiness report");

let pkg = "";
pkg += "You are packaging the final EEC-IV research corpus under " + root + ".\n\n";
pkg += "READ the tree (list_dir, grep, sample read_file on key docs). Do not invent files that are not there.\n\n";
pkg += "DELIVERABLES:\n";
pkg += "1. " + root + "/README.md — master index:\n";
pkg += "   - Purpose (diagnostics + 8061/8065 emulator for genuine dumps)\n";
pkg += "   - Directory map with one-line descriptions and relative links\n";
pkg += "   - Quick-start reading order for (a) diagnostics (b) emulator implementers\n";
pkg += "   - Status of ROM dumps (what is present under 09-calibrations/roms/)\n";
pkg += "   - Top open questions still blocking emulator work\n\n";
pkg += "2. " + root + "/00-index/README.md — index hub linking CROSS-REFERENCE, GLOSSARY, SOURCE-CATALOG, CONFLICTS\n";
pkg += "3. " + root + "/08-emulator-notes/readiness-report.md — honest assessment:\n";
pkg += "   - What is known well enough to start a CPU core\n";
pkg += "   - What is missing for running genuine dumps\n";
pkg += "   - Suggested implementation milestones (M0 fetch/decode, M1 ALU, M2 interrupts, M3 timers/HSI, M4 load dump, ...)\n";
pkg += "   - Test plan ideas using any dumps present\n\n";
pkg += "4. " + root + "/00-index/READING-ORDER.md — guided paths\n";
pkg += "5. Optionally refresh " + root + "/00-index/SOURCE-CATALOG.md if stale\n\n";
pkg += "emulator_readiness should be a short paragraph in the structured output summarizing readiness.\n";
pkg += "stats: approximate counts of markdown files, sources, dumps found.\n";
pkg += "master_index_path must be the path to the main README.\n";

let r_pkg = agent(pkg, #{
    label: "package",
    capability_mode: "all",
    output_schema: package_schema,
});

if r_pkg == () || !r_pkg.success {
    pause("infra", "Package agent failed — inspect corpus and resume.");
}

// Scratch summary for workflow UI
let report = "";
report += "# EEC-IV research workflow result\n\n";
report += "- Root: " + root + "\n";
report += "- Depth: " + depth + "\n";
report += "- Topic researchers OK: " + topics_ok.to_string() + " / failed: " + topics_fail.to_string() + "\n";
report += "- Gap fill OK: " + gaps_ok.to_string() + " / " + gap_jobs.len().to_string() + "\n";
if r_rom != () && r_rom.success {
    report += "- ROM phase: " + r_rom.output.status + " — " + r_rom.output.summary + "\n";
} else {
    report += "- ROM phase: failed or incomplete\n";
}
if r_pkg != () && r_pkg.success {
    report += "- Package: " + r_pkg.output.status + "\n";
    report += "- Master index: " + r_pkg.output.master_index_path + "\n";
    report += "- Emulator readiness: " + r_pkg.output.emulator_readiness + "\n";
    if r_pkg.output.stats != () {
        report += "- Stats: " + r_pkg.output.stats + "\n";
    }
    report += "\n## Summary\n\n" + r_pkg.output.summary + "\n";
}

let scratch_path = write_scratch_file("eec-iv-research-summary.md", report);
log("Wrote scratch summary " + scratch_path);

complete(#{
    root: root,
    depth: depth,
    topics_ok: topics_ok,
    topics_fail: topics_fail,
    gaps_filled: gaps_ok,
    master_index: r_pkg.output.master_index_path,
    emulator_readiness: r_pkg.output.emulator_readiness,
    summary_path: scratch_path,
    summary: r_pkg.output.summary,
});
