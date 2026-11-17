# Fabric concept scenes (from the concept videos)

Five short concept videos show how Fabric composes screens. The videos are in [videos/](videos/). This file describes each one in text so the composer can be built and tested against them. Each scene becomes a scripted test in `tools/scenarios` (see [PLAN.md](../PLAN.md), P5 and P6 and the testing plan).

## What all five videos share

- **Whole screens, not cards.** Each moment is one composed screen: one leading task large and sharp, the others small, dim and blurred at the edges. There are no boxes or borders.
- **Several devices composed together.** Every scene pairs devices (phone and watch, laptop and phone, tablet and TV, TV and watch). Each device shows a different, complementary part of the same moment. One device can point at another, for example "Aanya's homework is on the kitchen tablet" on the TV.
- **Transitions go through focus.** When the leader changes, the whole screen softens into blur tinted with the incoming task's light, then the new composition sharpens. A touch shows a ripple at the touch point, the cause of the change.
- **Light per task.** Each task carries its own ambient colour: warm for food and the door, purple for meetings and games, green for catch-up and homework, blue for travel.
- **Interruptions wait for a natural break.** The homework question waits "until this step settles". The rider at the door appears at the lap break. A work message is held until the race ends. Calls are held during focus, but family can still reach the person.
- **Anticipation fills the screen.** Content is fitted to the time left ("up next and fits the ride: race warm-up, 35 s"). Things are prepared for the next place ("Deck v3 opens on the room screen as you walk in", "Contract v2 downloading for the flight"). Help is offered before it is asked for ("Kids are hungry: café, 3 min walk").
- **Links across tasks.** The cab scene notices that the shoe in the reel is the shoe being considered.
- **Personal, generated wording.** Lines are written for the person and the moment: "212 g, 40 g lighter than yours", "You speak third, after Priya and Dev", "11 more read and summarised for you. None need a reply."
- **Audio is part of the composition.** The run mix is lowered while the reel plays and fades out in the lobby. The update is read aloud in earbuds.
- **Countdowns everywhere.** Amber bars and rings for deadlines, and an arc along the watch rim.

## 1. Cab ride to the office (phone, about 19 s)

| Moment | Leader | Rest of the screen |
| --- | --- | --- |
| 14 min out | Feather Run 3 shoe: price, weight compared with his current pair, rating, "10 min left to order for Friday", Buy, four other options | Ride (driver, plate, share trip, call, fare); reel "10K pacing" paused; standup at 10:00 with his three points; Arun's request to move a review, answered "Yes"; music: morning run mix |
| 11 min (he touches the reel) | The reel takes the top half with warm light; the touch ripple shows the cause; "Up next and fits the ride: race warm-up, 35 s" | Shoe drops back, "the shoe in this video", Buy and "8 min to order" kept; ride shrinks to minutes and plate; music lowered while the reel plays |
| 8 min ("read my update") | Standup: "Your update, ready to say", read aloud with progress (0:09 of 0:40), speaking order, flagged legal item in amber | Shoe and reel fold into a band at the top ("Reel paused at 0:25, saved with 2 more for lunch"); next turn of the ride |
| Arrival | Gate 2: where the driver stops, the walk to Room 4B, fare paid, tip and rating | Standup now carries the amber bar (starts in 9 min), notes go to earbuds, deck goes to the room screen; "Shoes ordered, Friday 6 to 8 pm. 3 reels saved for lunch at 1:00"; trip sharing ends on stepping out |

## 2. Deep work at the office (laptop and phone, about 15 s)

| Moment | Laptop | Phone |
| --- | --- | --- |
| Writing | Report section 3 sharp and large, with chart; design review at 10:30 with amber bar and attendee faces at top right; lunch and "14 messages held" far back and dim | 10:20, Focus on, "Design review in 10 min", "2 calls held, none urgent. Family can still reach you" |
| 1 min to the review | Purple light; "Starts in 1 minute", attendees, her two points, Join / Join muted / Open agenda; report steps back with "Saved. You stopped at section 3, paragraph 3" | Amma calls; one tap answers "In a meeting, call you at 1?" |
| After the review | Green light; "3 things need you" with Approve, Ask a question and a suggested reply; "11 more read and summarised"; "Back to section 3? Resume where you stopped"; lunch "at reception 12:40"; review notes saved | 11:05, "3 things need you on your laptop", "Amma: OK, call at 1" with a countdown to 1:00 |

## 3. Evening at home (kitchen tablet and living-room TV, about 15 s)

| Moment | Tablet | TV |
| --- | --- | --- |
| Cooking | Recipe step 4 of 6 "Stir in the cream, simmer 6 min", warm pan illustration, simmer ring counting down; Aanya's question "What's 3/4 + 1/8?" waiting, "Ready to explain when this step settles"; groceries in 12 min | Cricket score, "Dinner in about 15 min" |
| Homework | Green light; "3/4 + 1/8 = 7/8" with fraction circles, "Show Aanya step by step", "Give her a hint"; simmer timer keeps counting in the corner; pan shrinks to the lower left | A wicket falls: "Wicket, Kohli c Smith b Starc, 64", "Aanya's homework is on the kitchen tablet"; replay held on the TV |
| Groceries at the door | Blur transition, then the door camera in warm light: "Groceries at the door, 14 items. Milk swapped for Amul, same price", Unlock door, Check the list; recipe "Done. Turn off the stove"; "Aanya got 7/8 right" | Score, "Groceries at the door" |

## 4. Gaming with friends (TV and watch, about 15 s)

| Moment | TV | Watch |
| --- | --- | --- |
| Mid-race | Race full screen in purple light: position, lap, speed, "Kabir is 0.8 s ahead"; party chat at the left with a voice ring on the speaker; biryani order with countdown at the lower right; Priya's work message tiny and dim at the top right | Biryani ring "6 min", "Kabir is 0.8 s ahead" along the rim |
| Rider at the door | Blur transition, then the door camera in warm light: "Your biryani is here. Prepaid. Add a tip?", Unlock door, tip amounts; race paused at the lap break, "resumes in 0:40" | "Rider at the door, Tip ₹30", race resume arc along the rim |
| Race won | "1st, 2:41.3, your best on this track", confetti; friends react; only now "Held during the game: Priya sent Q4 deck feedback, 3 comments. Nothing urgent. Look at it tomorrow at 10?", Remind me at 10 / Open now; wind-down note | "1h 20m played tonight", "Priya's notes at 10 am" |

## 5. Airport, flight delayed (phone and watch, about 15 s)

| Moment | Phone | Watch |
| --- | --- | --- |
| Delayed | "Delayed 40 min, now leaves 8:10 pm, lands 10:25", amber bar to boarding 7:40, Keep this flight / Rebook; "Kids are hungry: café, 3 min walk, kids' combo, order ahead"; legal contract and Delhi cab (moved to 10:35) dim at the edges | "Delayed 8:10 pm, Gate B12", "Kids' café, 3 min walk" on the rim |
| Gate changed | Blur transition; "Gate changed C4, 12 min walk. Leave by 7:25"; walking route map with the café marked on the way; "Order ahead, kids' combo ready in 4 min"; contract downloading for the flight | Arrow, "C4, 12 min, turn left", "Leave by 7:25" countdown arc |
| Boarding | "Boarding now, group 3, Seat 14A" with the boarding pass QR; cab on landing booked; contract saved to read on board; snacks done | QR boarding pass, "Seat 14A, group 3" |
