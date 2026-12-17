/// Renders a report as text. Subclasses change the header, the lines or the footer.
open class Reporter {
    public init() {}

    open func header(_ title: String) -> String {
        "== \(title) =="
    }

    open func line(_ job: String, _ outcome: Outcome) -> String {
        "  \(job): \(outcome)"
    }

    open func footer(_ report: Report) -> String {
        report.succeeded ? "all \(report.results.count) jobs passed (cost \(report.cost))" : "failed: \(report.failed.joined(separator: ", "))"
    }

    public final func render(_ title: String, _ report: Report) -> String {
        var out = [header(title)]
        for r in borrow report.results {
            out.append(line(copy r.job, copy r.outcome))
        }
        out.append(footer(report))
        return out.joined(separator: "\n")
    }
}
