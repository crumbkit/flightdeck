import type { Place } from "@/lib/place";
import { Changes } from "./Changes";
import { Frame } from "./Frame";
import { List } from "./List";
import "./projects.css";
import { Questions } from "./Questions";
import { Show } from "./Show";
import { Tasks } from "./Tasks";

type Props = {
  /** The Projects place or one project's place. */
  place: Extract<Place, { view: "projects" } | { view: "project" }>;
  /** Called when the server refuses the page's token. */
  onSignedOut: () => void;
};

/**
 * The project pages, which load in their own file the first time one
 * shows: the Projects page, and one project's page with its Task tree,
 * Changes and Questions pages. Each page draws Board's reply as Board
 * sent it; Flightdeck stores none of it.
 */
export default function Projects({ place, onSignedOut }: Props) {
  if (place.view === "projects") {
    return <List board={place.board} status={place.status} onSignedOut={onSignedOut} />;
  }
  const { name, board, page, selected } = place;
  return (
    <Frame key={`${board ?? "/"} ${name}`} name={name} board={board} onSignedOut={onSignedOut}>
      {(shown, at, refetch) => {
        if (page === "tasks") {
          return <Tasks shown={shown} board={board} selected={selected} refetch={refetch} />;
        }
        if (page === "changes") {
          return <Changes shown={shown} board={board} refetch={refetch} />;
        }
        if (page === "questions") {
          return <Questions shown={shown} board={board} selected={selected} refetch={refetch} />;
        }
        return <Show shown={shown} board={board} at={at} refetch={refetch} />;
      }}
    </Frame>
  );
}
