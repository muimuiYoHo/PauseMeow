<template>
    <div class="侧边栏 展开">
        <div class="应用视觉">
            <img src="../assets/icon.png">
            <span>暂停喵</span>
        </div>
        <div class="新建项目" data-快捷键="Ctrl + N">
            <div :style="{ '--图标': `url( ${图标库.新建项目} )` }"></div>
            <span>新建项目</span>
        </div>
        <div class="分页"></div>
        <div></div>
    </div>
</template>

<script setup lang="ts">
import 图标库 from '../assets/图标/图标引入';

</script>

<style lang="scss">
.侧边栏 {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    transition: all .4s;
    overflow: hidden;
    padding: 0 0 0 var(--侧边栏左边界);
    width: var(--侧边栏收起宽度);
    background-color: var(--侧边栏-背景);
}
.展开 {
    width: 25%;
    padding: 0 var(--侧边栏左边界) 0 var(--侧边栏左边界);
}
.应用视觉 {
    height: 5%;
    display: flex;
    gap: .4rem;
    align-items: center;
    span {
        font-size: 1.3rem;
        font-family: "喵", "谷歌", "Microsoft YaHei", system-ui, sans-serif;;
    }
    img {
        height: 100%;
        aspect-ratio: 1;
        object-fit: cover;
    }
}
.新建项目 {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    height: 4.5%;
    border-radius: var(--新建项目圆角);
    border: var(--新建项目边框) 1px solid;
    color: var(--新建项目文本);
    background-color: var(--新建项目-背景);
    overflow: hidden;
    &:hover {
        background-color: var(--新建项目-悬停背景);
        &::after {
            content: attr(data-快捷键);
            right: var(--侧边栏左边界);
            opacity: 1;
        }
    }
    &::after {
        content: attr(data-快捷键);
        position: absolute;
        top: 50%;
        opacity: 0;
        right: calc(var(--侧边栏左边界) - var(--侧边栏左边界) * 2);
        color: var(--通用UI文本);
        transform: translateY(-50%);
        transition: all .3s;
        font-size: small;
    }
    & > :first-child {
        height: 50%;
        aspect-ratio: 1;
        background-color: var(--新建项目文本);
        -webkit-mask: var(--图标) center / contain no-repeat;
        mask: var(--图标) center / contain no-repeat;
    }
}
</style>