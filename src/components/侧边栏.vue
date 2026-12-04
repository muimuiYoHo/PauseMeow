<template>
  <aside class="侧边栏" :class="{ 收起 }">

    <div class="品牌区">
      <img src="../assets/icon.png" class="品牌logo" />
      <span class="品牌名1">Pause Meow</span>
      <span class="品牌名2">暂停喵</span>
    </div>

    <button type="button" class="新建项目" :data-快捷键1=" 收起 ? 'Ctrl+N' : undefined " data-快捷键="Ctrl+N">
      <Icon 图标名称="新建项目" 图标大小="Sol" />
      <span class="标签文本">新建项目</span>
    </button>
    <!-- <nav class="导航组" aria-label="代理">
      <button type="button" class="导航项" :class="{ 当前: 高亮 === 'Agent' }" :title="收起 ? '代理 Agent' : undefined" >
        <Icon 图标名称="星芒" 图标大小="Sol" />
        <span class="标签文本">代理 Agent</span>
      </button>
    </nav> -->

    <nav class="导航组" aria-label="分页">
      <button type="button" class="导航项" :title="收起 ? 'Wiki' : undefined" 当前激活>
        <!-- <Icon 图标名称="激活状态 ? 开始_激活 : 开始" 图标大小="Sol" /> -->
        <Icon 图标名称="开始_激活" 图标大小="Sol" />
        <span class="标签文本">开始</span>
      </button>
      <button type="button" class="导航项" :title="收起 ? '搜索' : undefined">
        <Icon 图标名称="工作" 图标大小="Sol" />
        <span class="标签文本">工作</span>
      </button>
      <button type="button" class="导航项" :title="收起 ? '导入' : undefined">
        <Icon 图标名称="导出" 图标大小="Sol" />
        <span class="标签文本">导出</span>
      </button>
    </nav>

    <nav class="导航组" aria-label="三级导航">
      <button type="button" class="导航项" :title="收起 ? '插件' : undefined">
        <Icon 图标名称="插件" 图标大小="Sol" />
        <span class="标签文本">插件</span>
      </button>
      <button type="button" class="导航项" :title="收起 ? '设置' : undefined">
        <Icon 图标名称="设置" 图标大小="Sol" />
        <span class="标签文本">设置</span>
      </button>
    </nav>

    <!-- 1级目录 空间 -->
    <!-- <div class="空间" :class="收起状态 ? 滚动条-隐藏 : 滚动条-主题"> -->
    <div class="空间 Ineed滚动条 滚动条-主题">

      <section class="项目空间" data-空间分类="最近"><!--  :class="{ 折叠 }" -->
        <div class="空间分类头">
            <!-- <Icon 图标名称="折叠状态 ? 文件夹 : 打开文件夹" /> -->
            <Icon 图标名称="文件夹" />
            <span class="空间分类名称">最近</span>
            <button type="button" class="新建子项目">
                <Icon 图标名称="定向新建项目" 图标大小="Terra" />
            </button>
        </div>
        <div class="空间列表">
            <div class="项目行" 激活><Icon 图标名称="项目" /><span>项目1</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
        </div>

        <!-- <p v-else class="树空态">
            <Icon 图标名称="知识域" 图标大小="Sol" />
            <span>还没有项目</span>
        </p> -->
      </section>

      <section class="项目空间">
        <div class="空间分类头">
            <Icon 图标名称="打开文件夹" />
            <span class="空间分类名称">分组1</span>
            <button type="button" class="新建子项目">
                <Icon 图标名称="定向新建项目" 图标大小="Terra" />
            </button>
        </div>
        <div class="空间列表">
            <div class="项目行"><Icon 图标名称="项目" /><span>项目1</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
            <div class="项目行"><Icon 图标名称="项目" /><span>项目2</span></div>
        </div>

        <!-- <p v-else class="树空态">
            <Icon 图标名称="知识域" 图标大小="Sol" />
            <span>还没有项目</span>
        </p> -->
      </section>
      <!-- <p v-else>
        工作区加载失败 Erorro-Date-001
        <button type="button" class="文本按钮" @click="">重试</button>
      </p> -->
    </div>

    <NodeActions ref="操作"/>
  </aside>
</template>

<script setup lang="ts">
// import { computed, onMounted, onUnmounted, ref } from 'vue'
import Icon from '../components/通用/图标.vue'

withDefaults(defineProps<{ 收起?: boolean }>(), { 收起: false })
</script>

<style scoped>
.侧边栏 {
  display: flex;
  flex-direction: column;
  gap: var(--间距-3);
  width: var(--宽-侧边栏-展开);
  padding: var(--侧边栏-外边距-上) var(--侧边栏-外边距) var(--侧边栏-外边距);
  border-radius: var(--圆角-浮岛);
  corner-shape: squircle;
  background-color: var(--侧边栏-背景);
  overflow: hidden;
  transition: all var(--动画时间-3);
}

.收起 {
  width: var(--宽-侧边栏-收起);
  .品牌区 {gap: var(--侧边栏-品牌区-内边距-收起);}
  .导航组 .导航项{gap: var(--侧边栏-导航项-内边距-收起) !important;}
  .空间 .项目空间 .项目行 {padding-left: calc(var(--项目行-边距) * 1.5);&::after {left: var(--间距-4);}}
  .空间 .空间分类名称 {opacity: 0;}
  .新建项目 .标签文本 {display: none;}
  .标签文本 {opacity: 0;}
  button[data-快捷键] {&::after {opacity: 0;}}
}
.标签文本 {transition: all var(--动画时间-1);}

.品牌区 {
  display: flex;
  align-items: center;
  gap: var(--间距-2);
  min-height: var(--间距-6);
  /* padding-inline: var(--间距-2); */
  color: var(--文本-主要);
  transition: all var(--动画时间-1);
  user-select: none;
}

.品牌logo {
  height: calc(var(--宽-侧边栏-收起) - var(--侧边栏-外边距) - var(--侧边栏-外边距));
  aspect-ratio: 1;
}

.品牌名1,.品牌名2 {
  font-family: "喵", "谷歌", "Microsoft YaHei", system-ui, sans-serif;
  line-height: var(--应用名称文本-行高);
  white-space: nowrap;
}
.品牌名1 {font-size: var(--应用名称文本-主要);}
.品牌名2 {
  font-size: var(--应用名称文本-次要);
  margin-bottom: auto;
}
button[data-快捷键] {
    &::after {
        position: absolute;
        content: attr(data-快捷键);
        top: 50%;
        right: calc(var(--间距-2) * -1);
        transform: translateY(-50%);
        color: var(--文本-提示);
        opacity: 0;
        transition: all var(--动画时间-1);
    }
}
button:is(.导航项)[当前激活] {
    &::before {
        height: 50%;
    }
}
button[当前激活] {
    color: var(--主题色) !important;
    background-color: var(--控件-背景-激活) !important;
}
.新建项目 {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--间距-2);
  height: var(--控件-高);
  padding: 0 var(--间距-2);
  border: 1px solid var(--控件-描边);
  border-radius: var(--圆角-4);
  corner-shape: squircle;
  background-color: var(--新建项目-背景);
  color: var(--文本-主要);
  font-family: inherit;
  font-size: var(--文本-正文);
  white-space: nowrap;
  cursor: default;
  transition: all var(--动画时间-1);
  overflow: hidden;
  &:hover {
    background-color: var(--新建项目-背景-预选择);
    &::after {
        right: var(--间距-2);
        opacity: 1;
    }
}
  &:active {background-color: var(--按下-背景);}
}

.导航组 {
  display: flex;
  flex-direction: column;
  gap: var(--间距-1);
}

.导航项 {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--侧边栏-导航项-内容间距);
  height: var(--控件-高);
  padding: 0 var(--侧边栏-导航项-内边距);
  border: none;
  border-radius: var(--圆角-3);
  corner-shape: squircle;
  background: transparent;
  color: var(--文本-主要);
  font-family: inherit;
  font-size: var(--文本-正文);
  white-space: nowrap;
  cursor: default;
  transition: all var(--动画时间-1);
  &:hover {background-color: var(--控件-背景-预选择);}
  &:active {background-color: var(--控件-背景-按下);transform: scale(.95);}
  /* &::before,&::after {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    width: 2px;
    transform: translateY(-50%);
    transition: all var(--动画时间-1);
  } */
  &::before {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    width: 2px;
    transform: translateY(-50%);
    transition: all var(--动画时间-1);
    height: 0%;
    border-radius: var(--圆角-胶囊);
    background-color: var(--主题色);
    transition: all var(--动画时间-1);
  }
}

.导航项.当前 {
  background-color: var(--控件-激活-背景);
  .图标 {color: var(--控件-激活-图标) !important;}
  &::before {height: 50%;}
}

.空间 {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: var(--间距-2);
  padding-right: var(--间距-1);
}

.项目空间 {
  display: flex;
  flex-direction: column;
  gap: var(--间距-1);
  flex-shrink: 0;
  overflow: hidden;
}
.项目空间.折叠 {
    height: var(--空间分类头-高);
}

.空间分类头 {
  display: flex;
  align-items: center;
  gap: var(--侧边栏-导航项-内容间距);
  min-height: var(--空间分类头-高);
  padding: 0 var(--间距-2);
  border-radius: var(--圆角-2);
  corner-shape: squircle;
  color: var(--文本-次要);
  font-size: var(--文本-正文);
  transition: all var(--动画时间-1);
  &:hover {
    /* .空间列表 {&::after {display: flex;}} */
    background-color: var(--控件-背景-预选择);
    .新建子项目 {display: flex;}
  }
  &:active {background-color: var(--控件-背景-按下);}
}

.空间分类名称 {
  font-size: var(--文本-小);
  font-weight: 600;
  white-space: nowrap;
  transition: all var(--动画时间-1);
}

.新建子项目 {
  display: none;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: var(--圆角-1);
  background: transparent;
  color: var(--文本-次要);
  margin-left: auto;
  cursor: default;
  &:hover {color: var(--控件-图标-预选择);}
  &:active {transform: scale(1.2);}
}

.空间列表 {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: var(--间距-1);
  overflow: hidden;
  /* 应该不需要更多关系提示 先不用 */
  /* &::after {
    content: '';
    position: absolute;
    display: none;
    top: 50%;
    left: 50%;
    transform: translate(-50%,-50%);
    height: 100%;
    width: 100%;
    z-index: -1;
  } */
}
.项目行[data-空间分类="最近"], .项目行 {
  min-height: var(--项目行-高);
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--间距-2);
  width: 100%;
  /* padding: 0 var(--间距-2); */
  border: none;
  border-radius: var(--圆角-2);
  corner-shape: squircle;
  background: transparent;
  color: var(--文本-次要);
  font-family: inherit;
  text-align: left;
  white-space: nowrap;
  cursor: default;
  transition: all var(--动画时间-1), background-color 0s;
  font-size: var(--文本-正文);
  &:hover {background-color: var(--控件-背景-预选择);}
  &:active {background-color: var(--控件-背景-按下);}
}
.项目行 {
  padding-left: var(--项目行-边距);
  /* padding-left: calc(var(--间距-2) + var(--间距-3) + var(--图标-中));17.5/13.75 */
  &::after {
    content: "";
    position: absolute;
    left: var(--间距-5);
    top: 50%;
    width: 1px;
    transform: translateY(-50%);
    height: 100%;
    background-color: var(--项目-提示线);
    transition: all var(--动画时间-1);
  }
  &::before {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    width: 2px;
    height: 0%;
    border-radius: var(--圆角-胶囊);
    background-color: var(--主题色);
    transform: translateY(-50%);
    transition: all var(--动画时间-1);
  }
}

.项目行[激活] {
  background-color: var(--控件-背景-激活) !important;
  color: var(--文本-主要);
  &::before {height: 60%;}
  &::after {opacity: 0;}
}

.项目图标 {
  color: var(--文本-次要);
}

.项目名 {
  overflow: hidden;
  flex: 1;
  text-overflow: ellipsis;
}

.树空态 {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--间距-1);
  padding: var(--间距-3);
  color: var(--文本-弱提示);
  font-size: var(--文本-小);
}

.树错误 {
  padding: var(--间距-2);
  font-size: var(--文本-小);
  color: var(--失败-字);
}

.文本按钮 {
  padding: 0;
  border: none;
  background: transparent;
  color: var(--主题色);
  font-family: inherit;
  font-size: inherit;
  cursor: default;
}
</style>
