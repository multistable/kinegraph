// SPDX-License-Identifier: Apache-2.0
//! The verdict of CI's last job: what it says of each way that a job ends, and that the workflow gives it every job.

use crate::tree::Tree;

/// The run is green when every job succeeded, red with a finding when one failed, and red with no verdict when one judged nothing.
///
/// Scenario: the verdict is asked of two jobs that succeeded; of one that failed, beside one that was skipped for it; of one cancelled, one skipped, one that ended in a word of no meaning, and one of which nothing is said; of no job; and of a file that is not there.
///
/// Expected behavior:
/// - the first exits 0;
/// - the second exits 1 with one finding, which names the job that failed, and only notes the other, with no word of running again;
/// - each of the rest exits 2, finds nothing, and says why there is no verdict, and to run again.
#[test]
fn only_a_run_whose_every_job_succeeded_is_green() {
    let tree = Tree::new("verdict", "");
    let said = |jobs: &str| {
        tree.write("needs.json", &format!("{{{jobs}}}"));
        tree.xtask("ci-ok needs.json")
    };
    let job = |name: &str, result: &str| {
        format!(r#""{name}": {{"result": "{result}", "outputs": {{}}}}"#)
    };
    let good = job("good", "success");

    let green = said(&format!("{good}, {}", job("other", "success")));
    assert_eq!((green.exit, green.err.as_str()), (Some(0), ""));
    assert_eq!(green.out, "ci-ok: each of the 2 jobs succeeded\n");

    let red = said(&[good.clone(), job("bad", "failure"), job("after", "skipped")].join(", "));
    assert_eq!((red.exit, red.out.lines().count()), (Some(1), 1));
    assert!(red.out.starts_with("::error "), "{}", red.out);
    assert!(red.out.contains("The job `bad` failed."), "{}", red.out);
    let note = "note: the job `after` ended `skipped`, and judged nothing\n";
    assert_eq!(red.err, note);

    let no_verdict = |said: crate::tree::Said, why: &str| {
        assert_eq!((said.exit, said.out.as_str()), (Some(2), ""), "{why}");
        let says = format!("No verdict, run again: {why}. — fix: ");
        assert!(said.err.contains(&says), "{}", said.err);
    };
    for word in ["cancelled", "skipped", "neutral"] {
        let jobs = format!("{good}, {}", job("other", word));
        no_verdict(said(&jobs), &format!("the job `other` ended `{word}`"));
    }
    no_verdict(said(r#""other": {}"#), "the job `other` ended `nothing`");
    no_verdict(said(""), "`needs.json` names no job");
    no_verdict(tree.xtask("ci-ok none.json"), "`none.json` names no job");
}

/// The workflow gives `ci-ok` every other job, and runs it however they end.
///
/// Scenario: this repository's `ci.yml`, and the action that its jobs take, are read by their lines.
///
/// Expected behavior:
/// - each job's line is its plain name and a colon, so that none is missed;
/// - `ci-ok` needs each other job of the file, and nothing else;
/// - it runs always, since GitHub counts a required check that was skipped as passed;
/// - what one job keeps for another is kept 3 days, each alike, as the verdict's advice says;
/// - its last line is the verdict alone, so that nothing after it ends the job otherwise;
/// - outside comments, neither file holds the word `continue-on-error`, by which GitHub reports a failed job or step as a success.
#[test]
fn every_job_is_judged_however_it_ends() {
    let github = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github");
    let held = |path: &str| std::fs::read_to_string(github.join(path)).unwrap();
    let (workflow, action) = (held("workflows/ci.yml"), held("actions/tools/action.yml"));
    let (_, jobs) = workflow.split_once("\njobs:\n").unwrap();
    let (_, last) = jobs.split_once("\n  ci-ok:\n").unwrap();
    let heads = jobs.lines().filter_map(|line| line.strip_prefix("  "));
    let heads = heads.filter(|line| !line.starts_with([' ', '#']));
    let names = heads.map(|line| {
        let name = line.strip_suffix(':').unwrap_or_default();
        let plain = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
        assert!(!name.is_empty() && name.chars().all(plain), "{line}");
        name
    });
    let names: Vec<&str> = names.filter(|name| *name != "ci-ok").collect();

    assert!(
        last.contains(&format!("\n    needs: [{}]\n", names.join(", "))),
        "{names:?}"
    );
    assert!(last.contains("\n    if: ${{ always() }}\n"));
    let code = |text: &'static str| {
        let lines = workflow.lines().map(str::trim);
        lines.filter(move |line| !line.starts_with('#') && line.contains(text))
    };
    assert!(code("retention-days").all(|line| line == "retention-days: 3"));
    let uploads = code("actions/upload-artifact@").count();
    assert_eq!(code("retention-days").count(), uploads);
    let judges = last.lines().last().unwrap().trim();
    assert_eq!(judges, "judge/xtask ci-ok needs.json");
    for line in workflow.lines().chain(action.lines()) {
        let comment = line.trim_start().starts_with('#');
        assert!(comment || !line.contains("continue-on-error"), "{line}");
    }
}
