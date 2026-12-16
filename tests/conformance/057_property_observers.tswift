// Property observers and computed properties with setters.
struct Thermostat {
    var target: Double = 20 {
        didSet {
            print("target changed from \(oldValue) to \(target)")
        }
    }
    var celsius: Double = 20
    var fahrenheit: Double {
        get { celsius * 9 / 5 + 32 }
        set { celsius = (newValue - 32) * 5 / 9 }
    }
}

var t = Thermostat()
t.target = 22.5
t.fahrenheit = 212
print(t.celsius)
t.celsius = 40
print(t.fahrenheit)
