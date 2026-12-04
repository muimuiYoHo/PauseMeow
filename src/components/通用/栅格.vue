<template>
    <div class="栅格">
                    <!-- <div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                    </div> -->
                    <div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                        <div></div>
                    </div>
                </div>
</template>
<style lang="scss">
.栅格 {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    display: flex;
    pointer-events: none;
    > div {
        position: absolute;
        display: flex;
        justify-content: space-between;
        top: 0;
        left: 0;
        bottom: 0;
        right: 0;
        gap: var(--栅格-间距);
        padding: 0 var(--内容区-内边距);
        > * {
            // width: calc((100cqw - 2 * var(--内容区-内边距) - (var(--栅格-列数) - 1) * var(--栅格-间距)) / var(--栅格-列数));
            background-color: #f8adfb80;
            flex-grow: 1;
        }
    }
}
</style>