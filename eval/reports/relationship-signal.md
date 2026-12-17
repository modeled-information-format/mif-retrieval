# The relationship as the signal: trial

**Status: not run yet.** This part was committed before any of the new questions was run or read.

What is tried is design decision D53. It is compared with `main` (571e791) on the same copies of the same indexes.

## The questions

Written for this by agents that were told nothing of how the tool works and saw only the facts or the notes. The facts and notes were drawn by a script, and none of the combinations was used in the last sealed set. But 16 of the 60 on design-patterns rest on a single fact that an earlier set asked for in some form, so they are new wordings of known facts.

| Set | EA kit vault | design-patterns-for-ai |
|---|---|---|
| About relationships | 80 | 60 |
| About what a text says | with the other vault, 79 | |

Half of the relationship questions have the exact titles and half refer to a note as a person would in conversation. About half do not say the kind in full.

| File | SHA-256 |
|---|---|
| Relationship questions | `00de55e46b88f4ac4e3d49a79707bf05d51a2461edde4ea677f14961c256e47f` |
| Their answers | `b77383cbd2de90c6f58e9532aed3059caa3e49914fd9ce2873a0a9a5c996b8e8` |
| Text questions | `8dba1cd6456f79cecec59a440b03327cf5adb19a31f462a598f1b9bca71319a4` |
| Their answers | `b062c5da79e9a27a3f06437135b8691a7b95c99d26fc6a28c793c71a5b5708b5` |

## The rule

A question is right when a right note is in the first ten. Both programs answer every question once. The trial passes only if all of these hold:

1. **EA kit, relationships:** it finds at least a third of those that `main` misses, net of those that it loses.
2. **design-patterns, relationships:** no net loss; and a net gain if `main` misses five or more.
3. **Text, each vault:** it loses no more than it gains.
4. **Relationship questions that do not say the kind, both vaults together:** more gains than losses.
5. No stored baseline falls, and `just check` passes.

If one fails, the trial has failed, and it is not merged.
