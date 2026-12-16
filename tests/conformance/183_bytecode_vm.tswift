// A tiny bytecode interpreter: an instruction enum with conditional and unconditional jumps,
// memory cells, a step counter, and two programs (a factorial and a countdown sum).
enum Instr {
    case push(Int)
    case load(Int)
    case store(Int)
    case add
    case sub
    case mul
    case jumpIfZero(Int)
    case jump(Int)
    case halt
}

struct VM {
    var stack: [Int] = []
    var memory = Array(repeating: 0, count: 4)
    var pc = 0
    var steps = 0

    mutating func binary(_ f: (Int, Int) -> Int) {
        let b = stack.removeLast()
        let a = stack.removeLast()
        stack.append(f(a, b))
    }

    mutating func run(_ program: [Instr]) {
        while pc < program.count {
            steps += 1
            let ins = program[pc]
            pc += 1
            switch ins {
            case .push(let v): stack.append(v)
            case .load(let a): stack.append(memory[a])
            case .store(let a): memory[a] = stack.removeLast()
            case .add: binary { $0 + $1 }
            case .sub: binary { $0 - $1 }
            case .mul: binary { $0 * $1 }
            case .jumpIfZero(let t):
                if stack.removeLast() == 0 {
                    pc = t
                }
            case .jump(let t): pc = t
            case .halt: return
            }
        }
    }
}

// memory[0] = n, memory[1] = accumulator
let factorial: [Instr] = [
    .push(5), .store(0), .push(1), .store(1),
    .load(0), .jumpIfZero(15),
    .load(1), .load(0), .mul, .store(1),
    .load(0), .push(1), .sub, .store(0),
    .jump(4),
    .load(1), .halt,
]
var vm = VM()
vm.run(factorial)
print(vm.stack, vm.memory, vm.steps)

// memory[2] = sum, memory[3] = i; runs off the end instead of halting
let countdown: [Instr] = [
    .push(0), .store(2), .push(10), .store(3),
    .load(3), .jumpIfZero(15),
    .load(2), .load(3), .add, .store(2),
    .load(3), .push(1), .sub, .store(3),
    .jump(4),
    .load(2),
]
var vm2 = VM()
vm2.run(countdown)
print(vm2.stack, vm2.memory[2], vm2.steps, vm2.pc)
