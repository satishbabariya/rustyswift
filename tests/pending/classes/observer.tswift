// Observer/delegate: a class-constrained protocol and a weak back-reference.

protocol TemperatureObserver: AnyObject {
    func temperatureDidChange(to value: Int)
}

final class Thermostat {
    weak var observer: (any TemperatureObserver)?
    var temperature = 20

    func update(_ value: Int) {
        temperature = value
        observer?.temperatureDidChange(to: value)
    }
}

final class Screen: TemperatureObserver {
    let name: String
    var shown: [Int] = []

    init(name: String) {
        self.name = name
    }

    func temperatureDidChange(to value: Int) {
        shown.append(value)
        print("\(name) shows \(value)")
    }

    deinit {
        print("\(name) removed")
    }
}

func notify<T: TemperatureObserver>(_ observer: borrowing T, _ value: Int) {
    observer.temperatureDidChange(to: value)
}

func run() {
    let thermostat = Thermostat()
    var screen: Screen? = Screen(name: "hall")
    thermostat.observer = screen
    thermostat.update(22)
    thermostat.update(25)
    notify(screen!, 30)
    print(screen!.shown)
    print(thermostat.observer === screen, thermostat.observer != nil)
    screen = nil
    print(thermostat.observer == nil)
    thermostat.update(18)
    print(thermostat.temperature)
}

run()
