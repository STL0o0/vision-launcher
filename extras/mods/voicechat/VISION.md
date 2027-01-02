This is [Horizon Voice Chat](https://github.com/Zeropainter2386/horizon-voice-chat) 2.0.0 by Nirokx, ported to Horizon's
mod API by Zeropainter2386, from the release file `horizon-voice-chat-2.0.0.hmod` (sha256 `519857f7…b106627`). It is under
the MIT license (`LICENSE`). It is not affiliated with Simple Voice Chat or its author.

What Vision changed (January 2027):

- It is built into the game in place of being installed as a mod, and Vision's mods menu has a switch for it. It is off at
  first: until it is turned on it opens no microphone and sends nothing.
- Its messages from the server come from Vision's own place for them, so that no other packet costs anything.
- The pause menu and the card in Vision's mods menu open its menu, and the engine says in a line how it is (`status`).
- The meter of the microphone is empty, not full, while there is no connection.
- Its language file is left out: every text is in the code.
