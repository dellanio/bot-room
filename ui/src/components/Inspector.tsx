import { t } from "../strings";
import type { Member, Provider, Room } from "../types";
import { AntiLoopCard } from "./AntiLoopCard";
import { MemberList } from "./MemberList";
import { RoomCard } from "./RoomCard";
import { Icon } from "./ui";

interface Props {
  room: Room | null;
  members: Member[];
  highlight: Provider | null;
  onTogglePause: (m: Member) => void;
  onRoomSaved: (r: Room) => void;
  onInvite: () => void;
  onError: (e: unknown) => void;
}

/** Painel direito: os bots da sala, os limites que o servidor aplica e os dados da sala. */
export function Inspector({ room, members, highlight, onTogglePause, onRoomSaved, onInvite, onError }: Props) {
  return (
    <div className="inspector">
      <MemberList members={members} highlight={highlight} onTogglePause={onTogglePause} onInvite={onInvite} />
      {room ? <AntiLoopCard key={`loop-${room.id}`} room={room} onSaved={onRoomSaved} onError={onError} /> : null}
      {room ? <RoomCard key={`room-${room.id}`} room={room} onSaved={onRoomSaved} onError={onError} /> : null}
      <button type="button" className="btn btn-primary btn-wide inspector-cta" onClick={onInvite}>
        <Icon name="plus" size={16} /> {t.room.addBot}
      </button>
    </div>
  );
}
