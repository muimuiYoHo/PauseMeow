<template>
  <!-- 表格喵 纯呈现表格：列/行纯 props，排序/选择等交互由使用方组合（P0 无业务） -->
  <table class="表格">
    <thead>
      <tr>
        <th v-for="列 in 列们" :key="列.键" scope="col" class="头格">{{ 列.标签 }}</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="(行, 序) in 行们" :key="序" class="行">
        <td v-for="列 in 列们" :key="列.键" class="格">{{ 行[列.键] }}</td>
      </tr>
    </tbody>
  </table>
</template>

<script setup lang="ts">
defineProps<{
  /** 列定义：键 = 行对象的字段名，标签 = 表头文字 */
  列们: { 键: string; 标签: string }[];
  /** 行数据（字段值先限定字符串/数值，复杂单元格后续按需扩展） */
  行们: Record<string, string | number>[];
}>();
</script>

<style scoped>
.表格 {
  width: 100%;
  border-collapse: collapse;
  font-size: var(--fs-body);
  line-height: var(--lh-body);
}
.头格 {
  padding: var(--sp-3) var(--sp-5);
  border-bottom: var(--bw-thin) solid var(--c-group-border);
  background-color: var(--c-group-bg);
  color: var(--c-group-label);
  font-size: var(--fs-caption);
  line-height: var(--lh-caption);
  font-weight: var(--fw-semibold);
  text-align: left;
  user-select: none;
}
.格 {
  padding: var(--sp-3) var(--sp-5);
  border-bottom: var(--bw-thin) solid var(--c-group-line);
  color: var(--c-text-primary);
}
.行:nth-child(even) {
  background-color: var(--c-alt-bg);
}
.行:hover {
  background-color: var(--c-row-hover);
}
</style>
