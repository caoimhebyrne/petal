# `petal` 🌸

Petal is a hobby programming language written in Rust. It has its own [intermediate representation](./crates/petal-ir),
and the compiler uses [Cranelift](https://cranelift.dev) to generate executable binaries.

> [!TIP]
> Petal also has a Discord server, feel free to join: https://discord.gg/GF4q4VSXwP.

## Example

```go
// The only type definition that is supported right now is a structure.
// A structure is just a collection of fields.
type Person = struct {
    age: u8,
};

// A function takes parameters, and returns a value, much like any
// other language.
func create_person() -> Person {
    // A structure value can be created by listing the fields to assign values
    // to within braces.
    return { .age = 20 };
}

// Each program _must_ have a main function.
//
// In this example, the `main` function returns `20`. The return value of
// `main` is the process' exit code.
func main() -> u8 {
    person: Person = create_person();

    // You can access the fields on a structure using `.`.
    return person.age;
}
```

<details>

<summary>Expand to view the Petal IR for the above example.</summary>

```
# create_person
function0 -> void {
    stack0: Person
block0(value0: Person*):
    value1: Person* = addr.stack stack0
    value2: u8 = 20
    value3: u8* = addr.field value1, 0
    store value2, value3
    value4: u8* = addr.field value0, 0
    value5: u8* = addr.field value1, 0
    value6: u8 = load value5
    store value6, value4
    return
}
# main
function1 -> u8 {
    stack0: Person
    stack1: Person
block0():
    value0: Person* = addr.stack stack0
    value1: Person* = addr.stack stack1
    call function0 (value1)
    value2: u8* = addr.field value0, 0
    value3: u8* = addr.field value1, 0
    value4: u8 = load value3
    store value4, value2
    value5: Person* = addr.stack stack0
    value6: u8* = addr.field value5, 0
    value7: u8 = load value6
    return value7
}
```

</details>

_Some more examples can be found in the [examples directory](./examples)._

## Project Status

Petal is a passion project! I try my best to work on it as frequently as possible, but it is not my main priority. The
project may go weeks, or even months, without any commits.

## License

This project is licensed under the MIT license, see the [LICENSE](./LICENSE) file for more information.

```

```
