import list from "./projects-list.json" with { type: "json" };
import board from "./projects-show-board.json" with { type: "json" };
import flightdeck from "./projects-show-flightdeck.json" with { type: "json" };

/**
 * The fake board's documents as `GET /api/projects`,
 * `GET /api/projects/board` and `GET /api/projects/flightdeck` send them.
 * They are copies of tests/golden/projects/list.json, show-board.json and
 * show-flightdeck.json, which the server's tests compare with what it
 * sends, and the acceptance journey compares them with the running
 * server's replies. The board project has every section; the flightdeck
 * project has questions that Board could not read on this poll.
 */
export const projectsList = list;
export const boardProject = board;
export const flightdeckProject = flightdeck;
