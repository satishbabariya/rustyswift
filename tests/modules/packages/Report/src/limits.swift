// A helper that a derive names only by a string (`@serde(default: "max")`): the file that
// uses it must still import it, or `max` is ambiguous with the runtime's.
func max() -> Int { 99 }
