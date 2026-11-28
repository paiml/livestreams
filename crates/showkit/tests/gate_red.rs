//! Red tests for the RM-1315-e rewrite: each asserts one of the four blocking findings is fixed.
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn shows() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root().join("shows"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    v.sort();
    v
}

/// Decoded terminal output of a termctrl recording (only the "output" events).
fn decoded(path: &std::path::Path) -> String {
    let text = std::fs::read_to_string(path).unwrap();
    let mut out = Vec::new();
    for line in text.lines() {
        if !line.contains("\"type\":\"output\"") {
            continue;
        }
        let Some(start) = line.find("\"bytes\":[") else {
            continue;
        };
        let body = &line[start + 9..];
        let body = &body[..body.find(']').unwrap()];
        out.extend(body.split(',').filter_map(|n| n.trim().parse::<u8>().ok()));
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn recorded_show_has_measured_facts() {
    for p in shows() {
        let recorded = std::fs::read_dir(p.join("scene"))
            .map(|d| {
                d.flatten()
                    .any(|x| x.file_name().to_string_lossy().ends_with(".termctrl"))
            })
            .unwrap_or(false);
        if recorded {
            assert!(
                p.join("facts.toml").exists(),
                "{} is recorded but has no facts.toml",
                p.display()
            );
        }
    }
}

#[test]
fn scenes_do_not_reset_host_home_or_path() {
    for p in shows() {
        for e in std::fs::read_dir(p.join("scene"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let f = e.path();
            if !f.to_string_lossy().ends_with(".term.toml") {
                continue;
            }
            let t = std::fs::read_to_string(&f).unwrap();
            for bad in [
                "export HOME=",
                "export PATH=",
                "/home/noah",
                "courses/paiml-show",
            ] {
                assert!(!t.contains(bad), "{} contains {bad}", f.display());
            }
        }
    }
}

#[test]
fn every_recorded_nvda_query_cites_a_passage() {
    let rec = root().join("shows/2026-11-24-nvidia-enron-rag/scene/rag.termctrl");
    // Whitespace is dropped: the echoed command wraps at the 100-column terminal width.
    let txt: String = decoded(&rec).split_whitespace().collect();
    let segs: Vec<&str> = txt.split("pmatquery").collect();
    let nvda: Vec<&&str> = segs
        .iter()
        .filter(|s| s.contains("grep'^nvda-10k-fy2026.txt'"))
        .collect();
    assert_eq!(nvda.len(), 4, "the recording must run the 4 nvda questions");
    for s in nvda {
        assert!(
            s.contains("nvda-10k-fy2026.txt:"),
            "no cited nvda passage in query block: {}",
            &s[..s.len().min(120)]
        );
    }
}

#[test]
fn ci_pins_toolchain_and_checks_advisories() {
    let ci = std::fs::read_to_string(root().join(".github/workflows/ci.yml")).unwrap();
    assert!(
        ci.contains("toolchain: stable"),
        "rust-toolchain step lacks a toolchain input"
    );
    assert!(
        ci.contains("cargo deny check advisories"),
        "pmat comply must run cargo deny check advisories"
    );
    assert!(
        !ci.contains("cargo deny fetch"),
        "cargo deny fetch checks no advisories"
    );
}

#[test]
fn shapes_bounds_equal_the_code_bounds() {
    let ttl = std::fs::read_to_string(root().join("shapes/show.shacl.ttl")).unwrap();
    for (key, lo, hi) in showkit::BOUNDS {
        let block = ttl
            .split("sh:property")
            .find(|b| b.contains(&format!("show:{key} ")))
            .unwrap_or_else(|| panic!("shapes lack show:{key}"));
        let num_after = |tag: &str| -> f64 {
            let i = block
                .find(tag)
                .unwrap_or_else(|| panic!("{key} lacks {tag}"));
            block[i + tag.len()..]
                .split_whitespace()
                .next()
                .unwrap()
                .trim_end_matches(';')
                .parse()
                .unwrap()
        };
        assert_eq!(num_after("sh:minInclusive"), *lo, "{key} min");
        assert_eq!(num_after("sh:maxInclusive"), *hi, "{key} max");
    }
}
