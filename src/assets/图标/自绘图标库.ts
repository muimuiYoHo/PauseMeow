// 自绘图标库喵 只收自己画的图标：内联 24×24 线性路径，或用自家 svg 文件
// 纪律：不引用谷歌图标库，自己一套名字自己管；查表在 通用/图标.vue
import 星芒 from './星芒.svg';

/** 把一段 24×24 的线性路径包成 mask 可用的 data URI */
export function 画(路径: string, 描边 = 1.8): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="${描边}" stroke-linecap="round" stroke-linejoin="round">${路径}</svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

export const 自绘图标表 = {
  /* ---------- 品牌 ---------- */
  星芒
} as const satisfies Record<string, string>;

export type 自绘图原名 = keyof typeof 自绘图标表;

/** 名字是否属于自绘图标（渲染入口合并两库时用） */
export function 是自绘图标(名: string): 名 is 自绘图原名 {
  return Object.prototype.hasOwnProperty.call(自绘图标表, 名);
}
