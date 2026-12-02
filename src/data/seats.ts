/**
 * さくらプラザ・ホール 座席定義
 * 出典: 公式座席表PDF (hall_zaseki2021.pdf) を seat-by-seat に転記した
 * ~/workspace/sakura-seats/research/seat-map-spec.md に完全準拠する。
 *
 * 公式固定席数: 1F 359 / 2F 92 / 合計 451（車いす席・親子席除く）
 * ただし図面に番号付きで描かれた 1F の席を数えると 369 席あり、公式数と
 * 10席差がある（2F は 92 で完全一致）。列ごとの再精読でも転記ミスではなく、
 * 図面そのものが公表数より多く描かれていることを確認した（2026-12-02）。
 * 施工会社（コトブキシーティング）の納入実績は「1F 363席（車イス2席含む）
 * ／2F 90席」で、固定椅子だけなら 1F 361・2F 90 とも読め、図面との差は
 * 1F 8席・2F 2席になる。どの資料を正としても図面の 369 席すべてが固定席
 * として存在するわけではない。
 *
 * 対策として、会場公表の内訳（1F 359）に合わせ、1F の次の10席を
 * 「販売対象外」として恒常的に扱う（NOT_FOR_SALE_IDS）:
 * - 16列 1〜4番・23〜26番（8席）: 親子室前の平坦部で、固定椅子として
 *   設置されていない可能性が最も高い
 * - 15列 1番・26番（2席）: 最後列の両端
 * これにより販売対象は 1F 359 / 2F 92 / 合計 451 となり、公式数と一致する。
 * 対象外の10席が本当に存在しないかは、ホール側との打ち合わせでの
 * 最終確認を推奨する（research/seat-map-spec.md の総数セクション参照）。
 * 本データ自体は「描かれた全席」を収録したままにし、販売可否は
 * SeatDef.notForSale で区別する。
 */

export type Floor = 1 | 2
export type SeatKind = 'normal' | 'side' | 'wheelchair' | 'parentRoom'
export type BlockName = 'left' | 'center' | 'right'

export interface SeatDef {
  id: string
  floor: Floor
  kind: SeatKind
  /** 通常席の列番号（サイド席・特殊席は null） */
  row: number | null
  /** ブロック（特殊席・サイド席は null） */
  block: BlockName | null
  /** 席番号（車椅子席は null） */
  number: number | null
  /** サイド席・車椅子席の左右 */
  side: 'L' | 'R' | null
  /** 見切れ席（舞台の一部が見えにくい席） */
  restrictedView: boolean
  /**
   * 販売対象外席（図面には描かれているが固定席として存在しない可能性が
   * 高く、恒常的に販売しない席）。公演ごとの販売設定（ブロック席）とは
   * 別物で、スタッフ操作でも販売対象に戻せない。対象は NOT_FOR_SALE_IDS。
   */
  notForSale: boolean
  /** 表記ルールに基づく表示名。例: 「1階 5列 12番」「2階 L席 3番」「車椅子席 L」「親子室 2番」 */
  label: string
  /** 座席表上の短い表示（番号 or L/R） */
  shortLabel: string
}

interface BlockSpec {
  block: BlockName
  from: number
  to: number
}

interface RowSpec {
  row: number
  blocks: BlockSpec[]
}

const B = (block: BlockName, from: number, to: number): BlockSpec => ({ block, from, to })
function range(from: number, to: number): number[] {
  const out: number[] = []
  for (let n = from; n <= to; n++) out.push(n)
  return out
}

/** 1階席: 列は舞台側から1〜16。12列と13列の間に横通路。 */
const ROWS_1F: RowSpec[] = [
  { row: 1, blocks: [B('left', 3, 5), B('center', 6, 20), B('right', 22, 24)] },
  { row: 2, blocks: [B('left', 2, 5), B('center', 6, 21), B('right', 22, 25)] },
  { row: 3, blocks: [B('left', 2, 5), B('center', 6, 20), B('right', 22, 25)] },
  { row: 4, blocks: [B('left', 1, 5), B('center', 6, 21), B('right', 22, 26)] },
  { row: 5, blocks: [B('left', 1, 5), B('center', 6, 20), B('right', 22, 26)] },
  { row: 6, blocks: [B('left', 1, 5), B('center', 6, 21), B('right', 22, 26)] },
  { row: 7, blocks: [B('left', 1, 5), B('center', 6, 21), B('right', 22, 26)] },
  { row: 8, blocks: [B('left', 1, 5), B('center', 6, 21), B('right', 22, 26)] },
  { row: 9, blocks: [B('left', 1, 5), B('center', 6, 21), B('right', 22, 26)] },
  { row: 10, blocks: [B('left', 1, 5), B('center', 6, 21), B('right', 22, 26)] },
  { row: 11, blocks: [B('left', 1, 5), B('center', 10, 21), B('right', 22, 26)] },
  { row: 12, blocks: [B('left', 1, 5), B('center', 10, 21), B('right', 22, 26)] },
  { row: 13, blocks: [B('center', 6, 21)] },
  { row: 14, blocks: [B('left', 1, 5), B('center', 6, 21), B('right', 22, 26)] },
  { row: 15, blocks: [B('left', 1, 5), B('center', 6, 21), B('right', 22, 26)] },
  { row: 16, blocks: [B('left', 1, 4), B('right', 23, 26)] },
]

/** 2階席: 列番号は21〜23。後方ほど横に広い扇形。 */
const ROWS_2F: RowSpec[] = [
  { row: 21, blocks: [B('left', 3, 6), B('center', 7, 22), B('right', 23, 26)] },
  { row: 22, blocks: [B('left', 2, 6), B('center', 7, 22), B('right', 23, 27)] },
  { row: 23, blocks: [B('left', 1, 6), B('center', 7, 22), B('right', 23, 28)] },
]

/** 見切れ席（2F）: 「2F-{列}-{番}」 */
const RESTRICTED_VIEW_IDS = new Set<string>([
  '2F-21-3', '2F-21-26',
  '2F-22-2', '2F-22-6', '2F-22-23', '2F-22-27',
  '2F-23-1', '2F-23-6', '2F-23-23', '2F-23-28',
])

/**
 * 販売対象外席（1F・計10席）: 「1F-{列}-{番}」
 * 図面の 1F 369席と会場公表の 1F 359席の差分10席を、存在しない可能性が
 * 最も高い席から指定したもの（冒頭コメント参照）。
 * - 16列は親子室前の平坦部で全8席（左1〜4番・右23〜26番）
 * - 15列は最後列の両端2席（1番・26番）
 */
export const NOT_FOR_SALE_IDS: ReadonlySet<string> = new Set<string>([
  '1F-16-1', '1F-16-2', '1F-16-3', '1F-16-4',
  '1F-16-23', '1F-16-24', '1F-16-25', '1F-16-26',
  '1F-15-1', '1F-15-26',
])

function buildSeats(): SeatDef[] {
  const seats: SeatDef[] = []
  const pushRows = (floor: Floor, rows: RowSpec[]) => {
    for (const spec of rows) {
      for (const blk of spec.blocks) {
        for (const num of range(blk.from, blk.to)) {
          const id = `${floor}F-${spec.row}-${num}`
          seats.push({
            id,
            floor,
            kind: 'normal',
            row: spec.row,
            block: blk.block,
            number: num,
            side: null,
            restrictedView: RESTRICTED_VIEW_IDS.has(id),
            notForSale: NOT_FOR_SALE_IDS.has(id),
            label: `${floor}階 ${spec.row}列 ${num}番`,
            shortLabel: String(num),
          })
        }
      }
    }
  }
  pushRows(1, ROWS_1F)
  // 車椅子席 L / R（1階11-12列にまたがる位置。便宜上11列に付随。固定席数に含まない）
  for (const side of ['L', 'R'] as const) {
    seats.push({
      id: `WC-${side}`,
      floor: 1,
      kind: 'wheelchair',
      row: null,
      block: null,
      number: null,
      side,
      restrictedView: false,
      notForSale: false,
      label: `車椅子席 ${side}`,
      shortLabel: side,
    })
  }
  // 親子室 1-6（1階16列の後方・室内。固定席数に含まない）
  for (const num of range(1, 6)) {
    seats.push({
      id: `OYAKO-${num}`,
      floor: 1,
      kind: 'parentRoom',
      row: null,
      block: null,
      number: num,
      side: null,
      restrictedView: false,
      notForSale: false,
      label: `親子室 ${num}番`,
      shortLabel: String(num),
    })
  }
  pushRows(2, ROWS_2F)
  // 2Fサイド席 L席 1-7 / R席 1-7（側面に縦7席ずつ）
  for (const side of ['L', 'R'] as const) {
    for (const num of range(1, 7)) {
      seats.push({
        id: `2F-SIDE-${side}-${num}`,
        floor: 2,
        kind: 'side',
        row: null,
        block: null,
        number: num,
        side,
        restrictedView: false,
        notForSale: false,
        label: `2階 ${side}席 ${num}番`,
        shortLabel: String(num),
      })
    }
  }
  return seats
}

export const ALL_SEATS: SeatDef[] = buildSeats()

export const SEAT_BY_ID: ReadonlyMap<string, SeatDef> = new Map(
  ALL_SEATS.map((s) => [s.id, s]),
)

export function seatById(id: string): SeatDef {
  const seat = SEAT_BY_ID.get(id)
  if (!seat) throw new Error(`未知の座席IDです: ${id}`)
  return seat
}

/** 1Fの通常席（図面に描かれた席）= 369。うち販売対象外が10席あるため、販売対象は359席 */
export const SEATS_1F_NORMAL = ALL_SEATS.filter((s) => s.floor === 1 && s.kind === 'normal')
/** 1Fの特殊席（車椅子2 + 親子室6）= 8 */
export const SEATS_1F_SPECIAL = ALL_SEATS.filter((s) => s.floor === 1 && s.kind !== 'normal')
/** 2Fの全席（通常78 + サイド14）= 92 */
export const SEATS_2F = ALL_SEATS.filter((s) => s.floor === 2)

export const WHEELCHAIR_SEATS = ALL_SEATS.filter((s) => s.kind === 'wheelchair')
export const PARENT_ROOM_SEATS = ALL_SEATS.filter((s) => s.kind === 'parentRoom')
export const SIDE_L_SEATS = ALL_SEATS.filter((s) => s.kind === 'side' && s.side === 'L')
export const SIDE_R_SEATS = ALL_SEATS.filter((s) => s.kind === 'side' && s.side === 'R')
export const RESTRICTED_VIEW_SEATS = ALL_SEATS.filter((s) => s.restrictedView)
/** 販売対象外席（1F・計10席）。ゾーン・空席数・自動割当のすべてから除外される */
export const NOT_FOR_SALE_SEATS = ALL_SEATS.filter((s) => s.notForSale)

export interface RowLayout {
  row: number
  blocks: { block: BlockName; seats: SeatDef[] }[]
}

function buildRowLayout(rows: RowSpec[]): RowLayout[] {
  return rows.map((spec) => ({
    row: spec.row,
    blocks: spec.blocks.map((blk) => ({
      block: blk.block,
      seats: range(blk.from, blk.to).map((num) =>
        seatById(`${spec.row >= 21 ? 2 : 1}F-${spec.row}-${num}`),
      ),
    })),
  }))
}

/** 描画用レイアウト: 1F（rows 1-16） */
export const ROW_LAYOUT_1F: RowLayout[] = buildRowLayout(ROWS_1F)
/** 描画用レイアウト: 2F（rows 21-23） */
export const ROW_LAYOUT_2F: RowLayout[] = buildRowLayout(ROWS_2F)

/** 1Fの列番号一覧（販売設定の一括切替などに使う） */
export function seatIdsOfRow(floor: Floor, row: number): string[] {
  return ALL_SEATS.filter((s) => s.floor === floor && s.kind === 'normal' && s.row === row).map(
    (s) => s.id,
  )
}

/**
 * おすすめ席: 1階センターブロックの5〜10列。
 * 根拠: さくらプラザ規模（約450席）のホールでは、舞台から近すぎず遠すぎない
 * 中ほどの列が、舞台全体を見渡せて表情も見える距離として定番の良席とされる。
 * センターブロックは左右の画角の歪みが小さく、音響のバランスも良い位置。
 * 前寄りの1〜4列は首を上げる角度になりやすく、11列以降は舞台まで距離が出る
 * こと、さらに12/13列間に通路があることから、5〜10列を「おすすめ」と定義する。
 * あくまで見やすさの目安であり、料金は他の席と同額。
 */
export const RECOMMENDED_SEAT_IDS: ReadonlySet<string> = new Set(
  ALL_SEATS.filter(
    (s) => s.floor === 1 && s.kind === 'normal' && s.block === 'center' && s.row !== null && s.row >= 5 && s.row <= 10,
  ).map((s) => s.id),
)

export function isRecommendedSeat(seatId: string): boolean {
  return RECOMMENDED_SEAT_IDS.has(seatId)
}
