// A small stack virtual machine: an instruction enum with payloads, labels resolved in an
// assembler pass, conditional jumps, calls with a return stack, and VM errors thrown out of
// the run loop.
// Ownership: label names used again are passed as `copy` (valid Swift 5.9+ on locals).
enum Instr {
    case push(Int)
    case pop
    case dup
    case swap
    case add, sub, mul, div, mod
    case lt, eq
    case jmp(String)
    case jz(String)
    case call(String)
    case ret
    case load(Int)
    case store(Int)
    case print
    case halt
    case label(String)
}

enum VMError: Error {
    case stackUnderflow(pc: Int)
    case divideByZero(pc: Int)
    case unknownLabel(String)
    case stepLimit
}

func assemble(_ program: [Instr]) throws -> (code: [Instr], labels: [String: Int]) {
    var code: [Instr] = []
    var labels: [String: Int] = [:]
    for ins in program {
        if case .label(let name) = ins {
            labels[name] = code.count
        } else {
            code.append(ins)
        }
    }
    for ins in copy code {
        switch ins {
        case .jmp(let l), .jz(let l), .call(let l):
            if labels[copy l] == nil { throw VMError.unknownLabel(l) }
        default:
            break
        }
    }
    return (code, labels)
}

struct VM {
    var stack: [Int] = []
    var memory = [Int](repeating: 0, count: 8)
    var returns: [Int] = []
    var output: [Int] = []
    var steps = 0

    mutating func pop(_ pc: Int) throws -> Int {
        guard let v = stack.popLast() else { throw VMError.stackUnderflow(pc: pc) }
        return v
    }

    mutating func run(_ program: [Instr], maxSteps: Int = 10_000) throws {
        let assembled = try assemble(program)
        let code = assembled.code
        let labels = assembled.labels
        var pc = 0
        while pc < code.count {
            steps += 1
            if steps > maxSteps { throw VMError.stepLimit }
            let at = pc
            pc += 1
            switch code[at] {
            case .push(let v): stack.append(v)
            case .pop: _ = try pop(at)
            case .dup:
                let v = try pop(at)
                stack.append(v)
                stack.append(v)
            case .swap:
                let b = try pop(at)
                let a = try pop(at)
                stack.append(b)
                stack.append(a)
            case .add, .sub, .mul, .div, .mod, .lt, .eq:
                let b = try pop(at)
                let a = try pop(at)
                switch code[at] {
                case .add: stack.append(a + b)
                case .sub: stack.append(a - b)
                case .mul: stack.append(a * b)
                case .div, .mod:
                    if b == 0 { throw VMError.divideByZero(pc: at) }
                    if case .div = code[at] { stack.append(a / b) } else { stack.append(a % b) }
                case .lt: stack.append(a < b ? 1 : 0)
                default: stack.append(a == b ? 1 : 0)
                }
            case .jmp(let l): pc = labels[l]!
            case .jz(let l):
                if try pop(at) == 0 { pc = labels[l]! }
            case .call(let l):
                returns.append(pc)
                pc = labels[l]!
            case .ret:
                guard let r = returns.popLast() else { throw VMError.stackUnderflow(pc: at) }
                pc = r
            case .load(let slot): stack.append(memory[slot])
            case .store(let slot): memory[slot] = try pop(at)
            case .print: output.append(try pop(at))
            case .halt: return
            case .label: break
            }
        }
    }
}

// factorial of 1...6 using a loop and a subroutine for multiplication bookkeeping
let factorials: [Instr] = [
    .push(1), .store(0),            // i = 1
    .push(1), .store(1),            // acc = 1
    .label("loop"),
    .load(0), .push(7), .lt, .jz("done"),
    .call("step"),
    .load(1), .print,
    .load(0), .push(1), .add, .store(0),
    .jmp("loop"),
    .label("step"),
    .load(1), .load(0), .mul, .store(1), .ret,
    .label("done"), .halt,
]

// gcd(1071, 462) and the digits of 9045 in reverse
let gcdDigits: [Instr] = [
    .push(1071), .push(462),
    .label("gcd"),
    .dup, .jz("gcdDone"),
    .dup, .store(2), .mod, .load(2), .swap,
    .jmp("gcd"),
    .label("gcdDone"), .pop, .print,
    .push(9045),
    .label("digits"),
    .dup, .jz("end"),
    .dup, .push(10), .mod, .print,
    .push(10), .div,
    .jmp("digits"),
    .label("end"),
]

func execute(_ name: String, _ program: [Instr], maxSteps: Int = 10_000) {
    var vm = VM()
    do {
        try vm.run(program, maxSteps: maxSteps)
        print("\(name): \(vm.output) steps=\(vm.steps) stack=\(vm.stack)")
    } catch VMError.stackUnderflow(let pc) {
        print("\(name): stack underflow at \(pc), output so far \(vm.output)")
    } catch VMError.divideByZero(let pc) {
        print("\(name): divide by zero at \(pc)")
    } catch VMError.unknownLabel(let l) {
        print("\(name): unknown label '\(l)'")
    } catch {
        print("\(name): \(error)")
    }
}

execute("factorials", factorials)
execute("gcd+digits", gcdDigits)
execute("underflow", [.push(1), .print, .add])
execute("div0", [.push(4), .push(0), .div, .print])
execute("badlabel", [.push(1), .jz("nowhere")])
execute("spin", [.label("top"), .jmp("top")], maxSteps: 50)
