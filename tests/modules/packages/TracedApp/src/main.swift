import Traced

print(currentRequest())
await handle("r1") {
    await Task.yield()
    print(currentRequest())
}
print(currentRequest())
