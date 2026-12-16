//! Fan-out and fan-in helpers.

use std::sync::Arc;

use tokio::task::JoinSet;

use crate::{Error, Step};

/// A tuple of steps that can be run concurrently by [`join`].
///
/// Implemented for tuples of two, three and four [`Step`]s. Use [`join_all`]
/// for a dynamic number of steps.
pub trait Join {
    /// The tuple of the steps' outputs, in the order of the steps.
    type Output;

    /// Builds one step that runs all the steps concurrently.
    fn into_step(self) -> Step<Self::Output>;
}

/// Runs a tuple of steps concurrently and returns their outputs in order.
///
/// If one step fails, the others are dropped and the first error is returned.
///
/// # Examples
///
/// ```
/// use choreograph::{Error, Step, join};
///
/// # #[tokio::main]
/// # async fn main() -> Result<(), Error> {
/// let a = Step::value("a", 1);
/// let b = Step::value("b", 2);
/// let sum = join((a, b)).map(|(a, b)| a + b);
/// assert_eq!(sum.run().await?, 3);
/// # Ok(())
/// # }
/// ```
pub fn join<J: Join>(steps: J) -> Step<J::Output> {
    steps.into_step()
}

macro_rules! impl_join {
    ($($step:ident: $ty:ident),+) => {
        impl<$($ty,)+> Join for ($(Step<$ty>,)+)
        where
            $($ty: Send + 'static,)+
        {
            type Output = ($($ty,)+);

            fn into_step(self) -> Step<Self::Output> {
                let ($($step,)+) = self;
                let join_name = format!("join({})", [$($step.name()),+].join(", "));
                Step::new(join_name, move || {
                    $(let $step = $step.clone();)+
                    async move { tokio::try_join!($($step.call(),)+) }
                })
            }
        }
    };
}

impl_join!(a: A, b: B);
impl_join!(a: A, b: B, c: C);
impl_join!(a: A, b: B, c: C, d: D);

/// Runs every step concurrently and returns their outputs in order.
///
/// If one step fails, the rest are dropped and the first error is returned.
///
/// # Examples
///
/// ```
/// use choreograph::{Error, Step, join_all};
///
/// # #[tokio::main]
/// # async fn main() -> Result<(), Error> {
/// let steps = vec![Step::value("a", 1), Step::value("b", 2)];
/// assert_eq!(join_all(steps).run().await?, vec![1, 2]);
/// # Ok(())
/// # }
/// ```
pub fn join_all<T>(steps: impl IntoIterator<Item = Step<T>>) -> Step<Vec<T>>
where
    T: Send + 'static,
{
    let steps: Arc<[Step<T>]> = steps.into_iter().collect::<Vec<_>>().into();
    Step::new("join_all", move || {
        let steps = Arc::clone(&steps);
        Box::pin(async move {
            let mut set = JoinSet::new();
            for (index, step) in steps.iter().enumerate() {
                let future = step.call();
                set.spawn(async move { (index, future.await) });
            }
            let mut results: Vec<(usize, T)> = Vec::with_capacity(steps.len());
            while let Some(joined) = set.join_next().await {
                let (index, result) = joined.map_err(Error::other)?;
                results.push((index, result?));
            }
            results.sort_by_key(|(index, _)| *index);
            Ok(results.into_iter().map(|(_, value)| value).collect())
        })
    })
}

/// Runs `f` once per item, with at most `concurrency` steps in flight at a
/// time, and returns the outputs in the order of the items.
///
/// `concurrency` below `1` is treated as `1`. If a step fails, the other
/// running steps are dropped and the first error is returned.
///
/// # Examples
///
/// ```
/// use choreograph::{Error, Step, for_each};
///
/// # #[tokio::main]
/// # async fn main() -> Result<(), Error> {
/// let doubled = for_each([1_u32, 2, 3], 2, |n| {
///     Step::new("double", move || async move { Ok(n * 2) })
/// });
/// assert_eq!(doubled.run().await?, vec![2, 4, 6]);
/// # Ok(())
/// # }
/// ```
pub fn for_each<I, T, F>(
    items: impl IntoIterator<Item = I>,
    concurrency: usize,
    f: F,
) -> Step<Vec<T>>
where
    I: Clone + Send + Sync + 'static,
    T: Send + 'static,
    F: Fn(I) -> Step<T> + Send + Sync + 'static,
{
    let items: Arc<Vec<I>> = Arc::new(items.into_iter().collect());
    let concurrency = concurrency.max(1);
    let f = Arc::new(f);
    Step::new("for_each", move || {
        let items = Arc::clone(&items);
        let f = Arc::clone(&f);
        Box::pin(async move {
            let total = items.len();
            let mut results: Vec<(usize, T)> = Vec::with_capacity(total);
            let mut next = 0;
            let mut set = JoinSet::new();
            while next < total && set.len() < concurrency {
                let index = next;
                next += 1;
                let future = f(items[index].clone()).call();
                set.spawn(async move { (index, future.await) });
            }
            while let Some(joined) = set.join_next().await {
                let (index, result) = joined.map_err(Error::other)?;
                results.push((index, result?));
                if next < total {
                    let index = next;
                    next += 1;
                    let future = f(items[index].clone()).call();
                    set.spawn(async move { (index, future.await) });
                }
            }
            results.sort_by_key(|(index, _)| *index);
            Ok(results.into_iter().map(|(_, value)| value).collect())
        })
    })
}
