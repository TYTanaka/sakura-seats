import { describe, expect, it } from 'vitest'
import {
  ALL_SEATS,
  NOT_FOR_SALE_IDS,
  NOT_FOR_SALE_SEATS,
  PARENT_ROOM_SEATS,
  RESTRICTED_VIEW_SEATS,
  SEATS_1F_NORMAL,
  SEATS_1F_SPECIAL,
  SEATS_2F,
  SIDE_L_SEATS,
  SIDE_R_SEATS,
  WHEELCHAIR_SEATS,
  seatById,
} from './seats'

describe('座席データの整合性（公式座席表PDFの転記仕様）', () => {
  it('1Fの通常席（図面に描かれた席）は369席', () => {
    expect(SEATS_1F_NORMAL.length).toBe(369)
  })

  it('1Fの特殊席は車椅子2 + 親子室6 = 8席', () => {
    expect(WHEELCHAIR_SEATS.length).toBe(2)
    expect(PARENT_ROOM_SEATS.length).toBe(6)
    expect(SEATS_1F_SPECIAL.length).toBe(8)
  })

  it('2Fは92席（公式数と一致）', () => {
    expect(SEATS_2F.length).toBe(92)
  })

  it('全席IDが一意である', () => {
    const ids = ALL_SEATS.map((s) => s.id)
    expect(new Set(ids).size).toBe(ids.length)
    expect(ALL_SEATS.length).toBe(369 + 8 + 92)
  })

  it('見切れ席は10席', () => {
    expect(RESTRICTED_VIEW_SEATS.length).toBe(10)
    const expected = [
      '2F-21-3',
      '2F-21-26',
      '2F-22-2',
      '2F-22-6',
      '2F-22-23',
      '2F-22-27',
      '2F-23-1',
      '2F-23-6',
      '2F-23-23',
      '2F-23-28',
    ]
    for (const id of expected) {
      expect(seatById(id).restrictedView, id).toBe(true)
    }
  })

  it('列ごとの席数が仕様表と一致する', () => {
    const expectedRowCounts: Record<string, number> = {
      '1-1': 21,
      '1-2': 24,
      '1-3': 23,
      '1-4': 26,
      '1-5': 25,
      '1-6': 26,
      '1-7': 26,
      '1-8': 26,
      '1-9': 26,
      '1-10': 26,
      '1-11': 22,
      '1-12': 22,
      '1-13': 16,
      '1-14': 26,
      '1-15': 26,
      '1-16': 8,
      '2-21': 24,
      '2-22': 26,
      '2-23': 28,
    }
    for (const [key, count] of Object.entries(expectedRowCounts)) {
      const [floor, row] = key.split('-').map(Number)
      const actual = ALL_SEATS.filter(
        (s) => s.floor === floor && s.kind === 'normal' && s.row === row,
      ).length
      expect(actual, `${floor}階 ${row}列`).toBe(count)
    }
    expect(SIDE_L_SEATS.length).toBe(7)
    expect(SIDE_R_SEATS.length).toBe(7)
  })

  it('ブロック範囲の端が仕様どおり', () => {
    // 1列は左3-5（1,2番は存在しない）
    expect(() => seatById('1F-1-1')).toThrow()
    expect(seatById('1F-1-3').number).toBe(3)
    // 13列は中央のみ
    expect(() => seatById('1F-13-1')).toThrow()
    expect(seatById('1F-13-6').number).toBe(6)
    // 16列は中央なし・左1-4/右23-26
    expect(() => seatById('1F-16-10')).toThrow()
    expect(seatById('1F-16-4').number).toBe(4)
    expect(seatById('1F-16-23').number).toBe(23)
    // 11列の中央は10番から（6-9番は車椅子席スペースで欠落）
    expect(() => seatById('1F-11-6')).toThrow()
    expect(seatById('1F-11-10').number).toBe(10)
    // 23列は28番まで
    expect(seatById('2F-23-28').number).toBe(28)
  })

  it('表示名が表記ルールどおり', () => {
    expect(seatById('1F-5-12').label).toBe('1階 5列 12番')
    expect(seatById('2F-21-3').label).toBe('2階 21列 3番')
    expect(seatById('2F-SIDE-L-3').label).toBe('2階 L席 3番')
    expect(seatById('2F-SIDE-R-5').label).toBe('2階 R席 5番')
    expect(seatById('WC-L').label).toBe('車椅子席 L')
    expect(seatById('WC-R').label).toBe('車椅子席 R')
    expect(seatById('OYAKO-2').label).toBe('親子室 2番')
  })
})

describe('販売対象外席（座席数調整・2026-12-02）', () => {
  it('対象は1F 15・16列の10席ちょうど', () => {
    const expected = [
      '1F-16-1',
      '1F-16-2',
      '1F-16-3',
      '1F-16-4',
      '1F-16-23',
      '1F-16-24',
      '1F-16-25',
      '1F-16-26',
      '1F-15-1',
      '1F-15-26',
    ]
    expect([...NOT_FOR_SALE_IDS].sort()).toEqual([...expected].sort())
    expect(NOT_FOR_SALE_SEATS.map((s) => s.id).sort()).toEqual(
      [...expected].sort(),
    )
    for (const id of expected) {
      expect(seatById(id).notForSale, id).toBe(true)
    }
  })

  it('販売対象は 1F 359 / 2F 92 / 合計 451 で公式数と一致する', () => {
    const sellable = ALL_SEATS.filter(
      (s) => s.kind === 'normal' || s.kind === 'side',
    ).filter((s) => !s.notForSale)
    expect(sellable.filter((s) => s.floor === 1)).toHaveLength(359)
    expect(sellable.filter((s) => s.floor === 2)).toHaveLength(92)
    expect(sellable).toHaveLength(451)
  })

  it('対象外はすべて1Fの15・16列で、特殊席・2Fは対象外でない', () => {
    for (const seat of ALL_SEATS) {
      if (seat.notForSale) {
        expect(seat.floor).toBe(1)
        expect(seat.row === 15 || seat.row === 16).toBe(true)
      }
    }
    for (const seat of [...WHEELCHAIR_SEATS, ...PARENT_ROOM_SEATS, ...SEATS_2F]) {
      expect(seat.notForSale).toBe(false)
    }
    // 15列の両端以外（2〜25番）と16列以外の列は販売対象のまま
    expect(seatById('1F-15-2').notForSale).toBe(false)
    expect(seatById('1F-15-25').notForSale).toBe(false)
    expect(seatById('1F-14-1').notForSale).toBe(false)
  })
})

describe('おすすめ席（Phase 2）', () => {
  it('すべて1階センターブロックの5〜10列で、95席ある', async () => {
    const { RECOMMENDED_SEAT_IDS, isRecommendedSeat } = await import('./seats')
    expect(RECOMMENDED_SEAT_IDS.size).toBe(95)
    for (const id of RECOMMENDED_SEAT_IDS) {
      const seat = seatById(id)
      expect(seat.floor).toBe(1)
      expect(seat.block).toBe('center')
      expect(seat.row).toBeGreaterThanOrEqual(5)
      expect(seat.row).toBeLessThanOrEqual(10)
    }
    expect(isRecommendedSeat('1F-7-13')).toBe(true)
    expect(isRecommendedSeat('1F-4-13')).toBe(false)
    expect(isRecommendedSeat('1F-7-3')).toBe(false) // 左ブロック
    expect(isRecommendedSeat('2F-21-14')).toBe(false)
  })
})
