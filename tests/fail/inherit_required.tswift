// error: 'required' initializer 'init(id:)' must be provided by subclass of 'Base'
// error: 'required' modifier must be present on all overrides of a required initializer
// not-error: __Class
class Base {
    let id: Int
    required init(id: Int) { self.id = id }
}

class Missing: Base {
    let extra: Int
    init(extra: Int) {
        self.extra = extra
        super.init(id: 0)
    }
}

class Unmarked: Base {
    override init(id: Int) {
        super.init(id: id)
    }
}
