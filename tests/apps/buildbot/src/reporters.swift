import PipeKit

/// A Markdown checklist.
final class MarkdownReporter: Reporter {
    override func header(_ title: String) -> String {
        "### \(title)"
    }

    override func line(_ job: String, _ outcome: Outcome) -> String {
        switch outcome {
        case .success: return "- [x] \(job)"
        case .skipped(let why): return "- [ ] ~~\(job)~~ (\(why))"
        case .failure(let why): return "- [ ] **\(job)**: \(why)"
        }
    }

    override func footer(_ report: Report) -> String {
        "_" + super.footer(report) + "_"
    }
}

/// One line per run: the jobs as letters, `.` for a skip and `!` for a failure.
final class CompactReporter: Reporter {
    override func header(_ title: String) -> String {
        title + ":"
    }

    override func line(_ job: String, _ outcome: Outcome) -> String {
        switch outcome {
        case .success: return " \(job.first!)"
        case .skipped: return " ."
        case .failure: return " !"
        }
    }

    override func footer(_ report: Report) -> String {
        report.succeeded ? " => pass" : " => fail"
    }
}
