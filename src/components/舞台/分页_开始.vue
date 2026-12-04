<template>
    <div class="开始页 分页">
        <div class="欢迎">
            <span>欢迎使用</span>
            <span class="应用名称">Pause Meow,</span>
            <span class="用户昵称">人</span>
        </div>
        <div class="列表搜索">搜索相关</div>
        <div class="最近项目">
            <div class="分类头">
                <div class="项目名称">名称</div>
                <div class="项目上次修改">
                    <span>上次修改</span>
                    <Icon 图标名称="向下箭头" 图标大小="Terra" />
                </div>
                <div class="项目大小">大小</div>
                <div class="项目类型">类型</div>
            </div>
            <div class="列表 Ineed滚动条">
                <project data-项目id="1">
                    <span data-值类型="项目名称">项目1</span>
                    <span data-值类型="项目上次修改">2026/07/21</span>
                    <span data-值类型="项目大小">2333 GB</span>
                    <span data-值类型="项目类型">Mui文件</span>
                </project>
                <project data-项目id="2">
                    <span data-值类型="项目名称">电电</span>
                    <span data-值类型="项目上次修改">2026/07/21</span>
                    <span data-值类型="项目大小">2333 TB</span>
                    <span data-值类型="项目类型">Mui文件</span>
                </project>
                <project data-项目id="3">
                    <span data-值类型="项目名称">Gemini是奶龙</span>
                    <span data-值类型="项目上次修改">2026/07/21</span>
                    <span data-值类型="项目大小">2333 PB</span>
                    <span data-值类型="项目类型">Mui文件</span>
                </project>
            </div>
        </div>
    </div>
</template>
<script setup lang="ts">
import Icon from '../../components/通用/图标.vue'
</script>
<style lang="scss">
.开始页 {
    display: flex;
    flex-direction: column;
    // background-color: rgb(214, 185, 185);
    min-height: 100%;
    overflow: hidden;
    border-radius: var(--圆角-浮岛);
    corner-shape: squircle;
    background-color: var(--背景-底层);
}
.欢迎 {
    display: flex;
    align-items: center;
    justify-content: center;
    // border:  rgb(17, 0, 255) 1px solid;
    gap: var(--间距-2);
    font-size: var(--文本-特大);
    padding: var(--栅格-1) 0;
    max-height: calc(38.2% - var(--栅格-1) * 2);
}
.列表搜索 {
    border:  rgb(17, 0, 255) 1px solid;
    width: var(--栅格-2);
    min-height: var(--控件-高);
    margin-left: auto;
}
.最近项目, .分类头, .列表, project {
    display: flex;
    align-items: center;
}
.最近项目 {
    flex-direction: column;
    width: var(--栅格-12);
    min-height: 0;
}
.分类头 {
    border-bottom:  var(--文本-次要) 1px solid;
    width: var(--栅格-12);
    min-height: var(--控件-高);
    gap: var(--内容区-内边距);
    > div {
        border-radius: var(--圆角-1);
        corner-shape: squircle;
    }
    .项目名称 {
        width: var(--栅格-6);
    }
    .项目上次修改 {
        width: var(--栅格-4);
        &:hover {background-color: var(--控件-背景-预选择);}
    }
    .项目类型, .项目大小 {
        width: var(--栅格-1);
    }
}
.列表 {
    flex-direction: column;
    project {
        border-bottom:  var(--文本-提示) 1px solid;
        width: var(--栅格-12);
        min-height: var(--栅格-1);
        gap: var(--内容区-内边距);
        color: var(--文本-次要);
        font-size: var(--文本-正文);
        &:hover {
            color: var(--文本-主要);
            background-color: var(--控件-背景-预选择);
        }
        span[data-值类型="项目名称"] {
            width: var(--栅格-6);
        }
        span[data-值类型="项目上次修改"] {
            width: var(--栅格-4);
        }
        span[data-值类型="项目类型"], span[data-值类型="项目大小"] {
            width: var(--栅格-1);
        }
    }
    
}
</style>