import Zoo

// A public class that is not open, and the non-open members of an open class, cannot be
// subclassed or overridden outside their module (#346).
// error-at: main.swift:9
// error: cannot inherit from non-open class 'Dog' outside of its defining module
// error: overriding non-open instance method outside of its defining module
// error: overriding non-open property outside of its defining module
class Puppy: Dog {}

class Cat: Animal {
    override func intro() -> String { "cat" }
    override var visits: Int {
        get { 0 }
        set {}
    }
    // (open: fine)
    override func speak() -> String { "meow" }
}
