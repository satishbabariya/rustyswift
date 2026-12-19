// `#available` checks an Apple platform version (#427).
// error: `#available` is not available in RustySwift: it checks an Apple platform version
// not-error: expected one of
if #available(macOS 10.15, *) {
    print("new")
}
