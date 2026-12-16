// error: a stream's buffering policy is not supported
let s = AsyncStream(Int.self, bufferingPolicy: .bufferingNewest(1)) { c in
    c.yield(1)
}
for await x in s {
    print(x)
}
