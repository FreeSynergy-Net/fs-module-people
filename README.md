# fs-module-people

The people module of FreeSynergy on the core object host: the contact records of persons and AI actors.

- One kind `person` (object `Person`) in `commands.toml` (format `fsp/1`, role module). The generic words create, update, get and list are the host's; the module's own words are the natives:
  - `me.create`: makes a record that describes the caller's actor (the host fills `describes` from the door stamp, never a parameter) and makes it the primary record when the actor has none.
  - `person.me.choose`: makes one of the caller's own records the primary one.
  - `person.delete`: the only way a record enters the trash (the primary record is refused).
- One kind `primary` (object `Primary`): at most one record per owner, written only by the natives.
- `PersonDirectory` / `DirectoryAccount` / `DirectoryFault`: the port the accounts connection implements (disable instead of unbind; binding an account to an existing person needs that person's confirmation).
- A core-line module is linked into the host; it ships no binary of its own.

Written with AI help (Claude Sonnet 5.5). Licence: MIT OR Apache-2.0.
