import Studio

// The library's main-actor declarations from the client's main-actor and async code.
@MainActor
func paint() -> String {
    let c = Canvas()
    c.draw("line")
    c.draw("arc")
    return render(c)
}

func remote() async -> String {
    let c = await Canvas()
    await c.draw("dot")
    return c.kind() + " " + (await render(c))
}

print(paint())
print(await remote())
print(describe(2))
