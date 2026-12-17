# 从采样到告警

传感器每秒记录一个读数。分析程序先过滤无效数据，再用上一时刻的结果平滑噪声。连续三次超过阈值才发出告警。

## 数据流

~~~mermaid
flowchart LR
    subgraph Input[数据采集]
        A([传感器]) --> B{读数有效？}
        B --> X[记录异常]
    end
    subgraph Process[实时分析]
        C[指数平滑] --> D{连续超限？}
        D -->|是| E[触发告警]
        D -->|否| F[(保存趋势)]
    end
    B --> C
    classDef alert fill:#fff2df,stroke:#cc6d16,color:#7a3706
    class E alert
~~~

## 计算平滑值

设 $x_t$ 是第 $t$ 次有效读数，权重为 $\alpha \in (0,1)$。初值取第一次观测结果。

$$
s_t = \begin{cases}
x_1 & \text{首个读数} \\
\alpha x_t + (1-\alpha)s_{t-1} & \text{后续读数}
\end{cases}
$$

取 $\alpha=0.25$，前两次读数为 20 和 24。新读数的权重较小，平滑值只增加了 1。

\begin{aligned}
s_2 &= 0.25 \times 24 + 0.75 \times 20 \\
    &= \underbrace{6}_{\text{当前贡献}} + \underbrace{15}_{\text{历史贡献}} \\
    &= \color{blue}{21}
\end{aligned}

## 告警处理

~~~mermaid
sequenceDiagram
    autonumber
    participant S as 传感器
    participant A as 分析服务
    participant N as 通知服务
    loop 每次采样
        S->>A: 上传读数
        Note over A: 更新平滑值
        alt 连续三次超限
            A->>N: 发送告警
            N-->>A: 确认接收
        else 未达到告警条件
            A-->>S: 继续采样
        end
    end
~~~

## 两路数据的相关性

把两个传感器的测量结果记为 $X$ 和 $Y$。协方差矩阵的对角线是各自的方差，另外两个元素表示它们一起变化的程度。

$$
\Sigma = \left[
\begin{array}{c|c}
\sigma_X^2 & \rho \sigma_X \sigma_Y \\ \hline
\rho \sigma_X \sigma_Y & \sigma_Y^2
\end{array}
\right]
$$

当 $\rho=0$ 时，两路数据不相关。若再假定它们服从联合正态分布，则两者独立。
