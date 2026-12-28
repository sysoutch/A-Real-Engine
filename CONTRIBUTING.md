# Contributing

Thank you for helping. A bug report with steps to repeat it is as welcome as code.

For something larger, open an issue first or ask on [Discord](https://urage.net/discord/), so that nobody works on the same thing twice.
`memory-bank/tasks.md` has the plan, and `memory-bank/architecture.md` says where things are.

## Build and try it

The [README](README.md#start) says what you need. Then:

```
cargo run --bin real_editor
```

Build programs without `-p`. With it, Cargo builds the whole engine once more with other settings.

## What to test

You do not have to run all tests. Before you open a pull request:

1. **Test only the crates you changed**, such as `cargo quick -p real_editor`. `quick` leaves out the examples, which have no tests.
2. **Try the change on your own computer**, in the editor or a game. This matters most, because no test sees whether a window
   freezes or a picture looks wrong.
3. **Run `cargo fmt`.** GitHub does not check the format on Linux.

If a test fails that has nothing to do with your change, say so and leave it as it is.

## What happens then

- GitHub runs all tests on Linux when a pull request changes the engine, the games or the guides. You see the result there.
- We test on Windows before we merge or publish it.

## In the pull request

- One topic for each. Two small ones are merged sooner than a large one.
- What was wrong or missing, and what is different now.
- What you tried and on which system, and **what you did not check**. A picture or clip helps if it can be seen.
- If an AI assistant wrote the code, read it before you send it. Assistants find the rules of this repository in `CLAUDE.md`.

## A few rules

- Something new in the editor or for scripts also needs its guide in `docs/`. Script functions work in every language: `CLAUDE.md` says where they go.
- No names, email addresses or passwords in files, and no models, pictures or sounds whose license does not allow it. Say where they are from.
- Your code is published under the [MIT license](LICENSE), like the rest.
