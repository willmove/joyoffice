# 多行推导与数学标注

## 从坐标变换到逆矩阵

对两个数 $a$ 和 $b$，同时求和与差。根据变换结果，可以还原这两个数。

\begin{alignedat}{2}
x &= a+b &\qquad a &= \frac{x+y}{2} \\
y &= a-b & b &= \frac{x-y}{2}
\end{alignedat}

把这个变换的矩阵记为 $M$。连续做两次变换，两个坐标都会加倍。

\begin{aligned}
 M^2 &= \begin{pmatrix}1 & 1 \\ 1 & -1\end{pmatrix}
         \begin{pmatrix}1 & 1 \\ 1 & -1\end{pmatrix} \\
     &= \begin{pmatrix}2 & 0 \\ 0 & 2\end{pmatrix} = 2I
\end{aligned}

因此 $M^{-1}=\frac{1}{2}M$。对一般的二阶矩阵，只要 $ad-bc \ne 0$，就有

$$
\begin{pmatrix}a & b\\c & d\end{pmatrix}^{-1}=
\frac{1}{ad-bc}
\begin{pmatrix}d & -b\\-c & a\end{pmatrix}
$$

## 积分、求和与连分式

对幂函数积分时，指数可以取非整数。下式给出积分收敛的条件。

$$
\boxed{\int_0^1 x^n \, dx = \frac{1}{n+1}}\quad\text{当 }n>-1
$$

对正整数的平方取倒数，只保留奇数项，所得级数的和可以用圆周率表示。

$$
\lim_{n\to\infty}\sum_{\substack{1\le k\le n\\k\text{ 为奇数}}} \frac{1}{k^2} = \frac{\pi^2}{8}
$$

从正数 $x$ 出发，连续三次取“加一后的倒数”，得到一个连分式。

$$
\color{blue}{x \xrightarrow[\text{重复三次}]{t\mapsto 1/(1+t)} \frac{1}{1+\frac{1}{1+\frac{1}{1+x}}}}
$$
