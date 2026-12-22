# Nematode simulator

## General coding
- The agent should stay exactly within its defined boundaries.
- It should never try to implement any feature or detail which has not been discussed and approved by the user.
- Implementation goes via a cycle of planing phases, in which the next steps are being discussed and finalised, and implement, which is when the agent is implementing that feature, and nothing else.
- The user can also make manual changes to the code.

### Git etiquette
- The agent should never use any git features which change the working space of the commit graph. 
- In particular, it should never use git add, git commit.
- It should also never git pull, fetch or push.
- It should only use git features, if at all, to identify changes being made, e.g. by using git diff, git ls-files, git grep, etc.
- All git changes are being decided upon and made by the user. 

### Tests

Tests protect promises, not implementation. A test is justified only if
something outside it depends on the behavior: a module relying on the result,
the user editing the config, a documented guarantee, or a specified interface.
If the behavior can change and only a test would notice, it is a design choice
and must not be tested.

#### What to test
- Contracts with a consumer: tick ordering, sensor signs and bounds, numeric
  thresholds, clamping, error surfacing, reproducible runs, the config format.
- Edges only where they are reachable, plausibly mishandled, and harmful:
  zero distance, an inclusive boundary, empty input to an algorithm that
  assumes non-empty.

#### What not to test
- Design choices: initial position, default tunables, config plumbing,
  internal layering, formatting, RNG choice.
- Coincidences: the sign of leftover energy, exact float residue, collection
  order.
- Dependencies and the compiler: serde round-trips, `Clone`, RNG uniformity,
  "the constructor stored the field".
- Absence of behavior in a helper; test the layer that promises the result.
- Trivia: inputs trivially handled by the algorithm, with no plausible failure.
- Duplicates: if another test fails for the same plausible change, extend that
  test instead of adding one.

#### Form
- One reason to fail: one promise, one plausible bug class. Split assertions
  that can fail for independent causes.
- `// given`, `// when`, `// then`; one action in `// when`.
- The given must be sharp: changing any important input in a meaningful way
  must make the test fail.
- Expected values are literals or independent calculations, never the config
  field or expression the implementation reads.
- Exact assertions for exact contracts; no inequalities that any monotone
  implementation would satisfy.
- The smallest given that exercises the promise. Long runs and large loops do
  not make a test stronger.
- One case per promise, plus a boundary if the boundary is promised. Do not
  enumerate equivalent paths.
- Deterministic and isolated: fixed seeds, no wall clock, cwd or ordering.
- The test name states the promise.

#### Justifying a test
Write the bug down as one sentence: "If <plausible change>, <consumer> gets
<wrong result>." If the sentence ends with "the test fails", do not write the
test. Also answer: which existing test already fails for the same change?

Coverage, symmetry and thoroughness are not reasons.

#### Maintaining tests
If an expectation has to change only because a tunable or design choice
changed, delete the test instead of updating it. Tests are liabilities; the
default is no test.