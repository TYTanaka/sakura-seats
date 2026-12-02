import { useState } from "react";
import type { CSSProperties } from "react";
import sections from "../../data/seat-sections.csv?raw";
import SegmentedControl from "./arc/segmented-control/segmented-control";
import type { Zone, ZoneId } from "./booking-api";

type Seat = { row: number; number: number; side: string; obstructed: boolean };
type PlottedZone = Exclude<ZoneId, "W">;
type Floor = 1 | 2;
type Bounds = { left: number; top: number; columns: number; rows: number };

const layout: Record<PlottedZone, Bounds> = {
  A: { left: 8, top: 1, columns: 16, rows: 4 },
  B: { left: 8, top: 5, columns: 16, rows: 6 },
  C: { left: 8, top: 11, columns: 16, rows: 7 },
  D: { left: 2, top: 1, columns: 5, rows: 11 },
  E: { left: 2, top: 12, columns: 5, rows: 6 },
  F: { left: 25, top: 1, columns: 5, rows: 11 },
  G: { left: 25, top: 12, columns: 5, rows: 6 },
  H: { left: 2, top: 9, columns: 30, rows: 3 },
  I: { left: 2, top: 1, columns: 30, rows: 7 },
};

// The same section data also seeds the server's seat inventory.
const seats = new Map<string, Seat[]>();
for (const section of sections.trim().split(/\r?\n/).slice(1)) {
  const [, row, side, zone, first, last, obstructed] = section.split(",");
  const blocked = new Set(obstructed.split("|").map(Number));
  const group = seats.get(zone) ?? [];
  for (let number = Number(first); number <= Number(last); number += 1) {
    group.push({ row: Number(row), number, side, obstructed: blocked.has(number) });
  }
  seats.set(zone, group);
}

function firstFloorRow(row: number) {
  return row + Number(row >= 13);
}

function seatPosition(zone: PlottedZone, seat: Seat) {
  const row = firstFloorRow(seat.row) - layout[zone].top + 1;
  switch (zone) {
    case "A":
    case "B":
    case "C":
      return { gridColumn: seat.number - 5, gridRow: row };
    case "D":
    case "E":
      return { gridColumn: seat.number, gridRow: row };
    case "F":
    case "G":
      return { gridColumn: seat.number - 21, gridRow: row };
    case "H":
      return { gridColumn: seat.number + Number(seat.number > 6) + Number(seat.number > 22), gridRow: seat.row - 20 };
    case "I":
      return { gridColumn: seat.side === "SR" ? 30 : 1, gridRow: seat.number };
  }
}

function ZoneBlock({ id, zone, disabled, selected, onSelect }: {
  id: PlottedZone;
  zone: Zone | undefined;
  disabled: boolean;
  selected: boolean;
  onSelect: (id: ZoneId) => void;
}) {
  const { left, top, columns, rows } = layout[id];
  const available = zone?.available ?? false;
  const position = {
    gridColumn: `${left} / span ${columns}`,
    gridRow: `${top} / span ${rows}`,
    "--block-columns": columns,
    "--block-rows": rows,
  } as CSSProperties;

  return (
    <button
      type="button"
      className="seat-block"
      data-zone={id}
      style={position}
      title={zone?.name}
      aria-label={`${id}ゾーン ${zone?.name ?? ""}${!available && !disabled ? "（選択不可）" : ""}`}
      aria-pressed={selected}
      disabled={disabled || !available}
      onClick={() => onSelect(id)}
    >
      <span className="seat-dots" aria-hidden="true">
        {seats.get(id)?.map((seat) => (
          <span key={`${seat.row}-${seat.side}-${seat.number}`} data-side={seat.side} style={seatPosition(id, seat)}
            className={seat.obstructed ? "seat-dot obstructed" : "seat-dot"} />
        ))}
      </span>
      <span className="seat-badge" aria-hidden="true">
        {selected && <span>✓</span>}{id}
        {!available && !disabled && <span className="seat-unavailable-symbol">×</span>}
      </span>
    </button>
  );
}

const floorZones: Record<Floor, PlottedZone[]> = {
  1: ["D", "A", "F", "B", "E", "C", "G"],
  2: ["I", "H"],
};
const floorOptions = [
  { value: "all", label: "全体" },
  { value: "1", label: "1階" },
  { value: "2", label: "2階" },
];
const firstFloorRows = Array.from({ length: 16 }, (_, index) => index + 1);
const secondFloorRows = [21, 22, 23];

export default function SeatMap({ zones, selected, disabled, onSelect }: {
  zones: Zone[];
  selected: ZoneId | null;
  disabled: boolean;
  onSelect: (id: ZoneId) => void;
}) {
  const [view, setView] = useState("all");
  const floors: Floor[] = view === "1" ? [1] : view === "2" ? [2] : [1, 2];
  const visibleIds = new Set<ZoneId>(floors.flatMap((floor) => floorZones[floor]));
  const listedZones = zones.filter((zone) => visibleIds.has(zone.id));
  const zoneById = new Map(zones.map((zone) => [zone.id, zone]));
  const wheelchair = zoneById.get("W");

  return (
    <section className="auditorium" aria-labelledby="seat-heading">
      <header className="auditorium-header">
        <div>
          <h2 id="seat-heading">座席エリアを選ぶ</h2>
          <p>図または一覧から選べます。座席番号は販売締切後にお知らせします。</p>
        </div>
        <SegmentedControl label="座席図の表示範囲" options={floorOptions} value={view} onValueChange={setView} />
      </header>
      <div className="auditorium-plan">
        <div className="auditorium-stage">舞台</div>
        {floors.map((floor) => (
          <section className="auditorium-floor" key={floor} aria-labelledby={`seat-floor-${floor}`}>
            <h3 id={`seat-floor-${floor}`}>{floor}階</h3>
            <div className={`seat-chart floor-${floor}`}>
              {floorZones[floor].map((id) => (
                <ZoneBlock key={id} id={id} zone={zoneById.get(id)} selected={selected === id}
                  disabled={disabled} onSelect={onSelect} />
              ))}
              {(floor === 1 ? firstFloorRows : secondFloorRows).map((row) => (
                <span className="row-marker" aria-hidden="true" key={row}
                  style={{ gridRow: floor === 1 ? firstFloorRow(row) : row - 12 }}>{row}</span>
              ))}
              {floor === 1 && <span className="cross-aisle" aria-hidden="true">通路</span>}
            </div>
          </section>
        ))}
        <div className="seat-legend" role="group" aria-label="座席図の凡例">
          <span><i className="legend-available" aria-hidden="true" />選択可</span>
          <span><i className="legend-selected" aria-hidden="true">✓</i>選択中</span>
          <span><i className="legend-unavailable" aria-hidden="true">×</i>選択不可</span>
        </div>
      </div>
      {listedZones.length > 0 && (
        <details className="seat-area-list">
          <summary>エリア一覧から選ぶ</summary>
          <ul>
            {listedZones.map((zone) => (
              <li key={zone.id}>
                <button type="button" data-zone={zone.id} disabled={disabled || !zone.available}
                  aria-pressed={selected === zone.id} onClick={() => onSelect(zone.id)}>
                  <strong>{zone.id}</strong><span>{zone.name}</span>
                  <small>{selected === zone.id ? "✓ 選択中" : zone.available ? "選択可" : "選択不可"}</small>
                </button>
              </li>
            ))}
          </ul>
        </details>
      )}
      <div className="accessible-zone">
        <div>
          <strong>車椅子席</strong>
          <p>同伴介護者は1名まで</p>
        </div>
        <button className="button" type="button" aria-pressed={selected === "W"} disabled={disabled || !wheelchair?.available}
          onClick={() => onSelect("W")}>
          {selected === "W" ? "✓ 選択中" : wheelchair?.available ? "車椅子席を選ぶ" : "選択不可"}
        </button>
      </div>
    </section>
  );
}
