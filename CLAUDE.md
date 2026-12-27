# CLAUDE.md

`README.md` is the tour of this repository, and `docs/` the account of it.
`tools/check.sh` runs every check, and is run before anything is claimed to work.

## Agents

- **Use an agent only when it is necessary**: work that is independent and can
  run beside the rest, or reading too broad to do in place. Anything a few
  commands can do is done directly.
- **No agent runs on a model higher than Opus 5.6 at low effort.** Set both
  each time one is started, a workflow's among them. A lower model is fine.
  A fork takes the model and effort of the session that starts it, so it is
  not used where those are higher.
