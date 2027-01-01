# Treatment: Overnight

**Idea:** a system that forgets cannot rot.
**Logline:** I built a system and deleted it. This one deletes itself.
**Device:** one teal tile. It is the caret that rubs out the first name and types the
second. It then becomes the first tile of the system, comes back at 00:07 to delete
everything, and the tiles fold into it at the end.
**Grammar:** teal stays, coral is broken or does not belong. Nothing else has a colour.
**Light:** dark from the first frame until morning, then light to the end.
**Sound:** five notes, D F G A C, one for each of the five tools. They go dead when the
tools stop and come back with LosOS.

Technique draw: `pick.py --seed 2336000685 --format launch --energy medium --seconds 48`.
Used: a change on its cause at 00:07, a pile-up of clutter, a cascade of rows, words that
light up in place, a breathing camera, and a tone that fills the frame at dawn. The rest of the draw did not suit the story.

## Beat sheet

Frames at 60 fps. A beat is 30 frames and a bar is 120. `src/timeline.rs` is the source.

| Frames | Line | Picture | Sound |
|---|---|---|---|
| 0–120 | I built my own OS. | Five tools land, two a beat, and join up. | One note each |
| 120–360 | One broke. All stopped. | `pm` turns coral, then the rest. Two restarts fail. | The same notes, dead |
| 360–645 | So I deleted it. | Tiles go, the name is rubbed out, one caret stays. | Keys, then near silence |
| 645–960 | LosOS deletes itself every night. | The caret types LosOS and grows into 65 tiles. Four turn teal. | The notes return, drums enter |
| 960–1200 | A home server gets messy. | Coral files turn up, faster and faster. | Dead notes crowd in |
| 1200–1440 | *00:07* | The caret backspaces the system, a column a keystroke. Only teal is left. | Clock ticks, the loudest hit, then keys |
| 1440–1680 | Your files stay. | The four tiles open and show their paths. | Warm F major |
| 1680–2010 | Every morning, brand new. | Daylight rises. Each day's mess is gone the next morning. | Full band, brighter |
| 2010–2250 | LosOS, losos.dasmat.us | The tiles fold into the caret and it types the name. | The five notes, then quiet |

The one planned hold is 570–645: an empty stage and a blinking caret.

## Changed after review

- The first tool breaks at 2.5 s instead of 4.5 s.
- "A day leaves a mess" became "A home server gets messy". Nothing else said what LosOS
  is for.
- The later nights now clear new mess. Before, they replaced a clean wall with the same
  clean wall.
- The loudest moment moved from the typing to 00:07.
- The salmon is gone. The caret does its work at 00:07 and on the end card.
