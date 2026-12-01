//! Rate limits: buckets that count requests in windows, in the database that every replica shares
//! (PLATFORM-011, PLATFORM-054 to PLATFORM-057). A budget, in `bytes`, is a bucket whose limit is
//! in bytes, and counts a request's bytes (PLATFORM-089).

mod bytes;

use std::{
    net::IpAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::{
    db::Database,
    errors::{Category, ErrorCode, Held, Internal, RequestError},
    hashing::HmacKey,
    telemetry::{metrics::Counter, names},
};

static REFUSALS: Counter<1> = Counter::new(
    "platform.rate_limit_refusals",
    "{request}",
    "Requests that a rate limit refused, by the kind of the bucket that refused them (PLATFORM-054).",
    [names::RATE_LIMIT_BUCKET],
);

/// What a bucket counts of a client's address: an IPv4 address's bytes, with one that arrived
/// mapped into IPv6 taken as its IPv4 address (PLATFORM-053), or an IPv6 address's /64 prefix,
/// which one subscriber holds whole, so a client can't escape a limit by moving within it
/// (PLATFORM-054). The IP limit counts it, and so does a per-action limit that counts by address,
/// such as AUTH-006's.
pub fn address(ip: IpAddr) -> Vec<u8> {
    match ip.to_canonical() {
        IpAddr::V4(address) => address.octets().to_vec(),
        IpAddr::V6(address) => address.octets()[..8].to_vec(),
    }
}

/// A kind of bucket: its name, which the rate-limit headers carry, and how many requests it
/// allows in each window. A budget is one whose limit is how many bytes it allows (PLATFORM-089).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bucket {
    /// The name, such as `ip` or `sign_in` (PLATFORM-056).
    pub name: &'static str,
    /// How many requests a window allows, or, for a budget, how many bytes.
    pub limit: u32,
    /// The window's length.
    pub window: Duration,
}

/// A bucket's state after it counted a request, or, for a budget, the request's bytes
/// (PLATFORM-089).
#[derive(Clone, Copy, Debug)]
pub struct Count {
    /// The bucket that counted.
    pub bucket: Bucket,
    /// The requests its window has counted, this one included, or, for a budget, the bytes.
    pub count: u32,
    /// How long until its window ends.
    pub resets_in: Duration,
    /// Whether the bucket is a budget, which counts bytes where another bucket counts requests
    /// (PLATFORM-089).
    pub bytes: bool,
}

impl Count {
    /// Whether the request is beyond the bucket's limit.
    pub fn refused(&self) -> bool {
        self.count > self.bucket.limit
    }

    /// The requests the window still allows, or, for a budget, the bytes.
    pub fn remaining(&self) -> u32 {
        self.bucket.limit.saturating_sub(self.count)
    }
}

/// Counts requests in buckets keyed by an HMAC of what they count (PLATFORM-057).
#[derive(Clone)]
pub struct RateLimiter {
    database: Database,
    key: HmacKey,
}

impl RateLimiter {
    /// A limiter that counts in `database`, keying buckets with `key`.
    pub fn new(database: Database, key: HmacKey) -> Self {
        Self { database, key }
    }

    /// Counts one request in the bucket of `bucket`'s kind for `value`, such as a client IP's,
    /// in one statement that commits at once (PLATFORM-011, PLATFORM-055). A request it refuses
    /// is counted in `platform.rate_limit_refusals`, by the bucket's kind.
    pub async fn count(&self, bucket: Bucket, value: &[u8]) -> Result<Count, Internal> {
        let key = self.key.hash(bucket.name, value);
        let (count, resets_in) = self.database.count(&key, bucket.window).await?;
        let count = Count {
            bucket,
            count,
            resets_in,
            bytes: false,
        };
        if count.refused() {
            REFUSALS.add(1, [bucket.name.into()]);
        }
        Ok(count)
    }
}

/// The buckets that counted one request, which the pipeline describes in the response's headers
/// (PLATFORM-056). Of the budgets, only one that refused the request is among them
/// (PLATFORM-089).
#[derive(Clone, Debug, Default)]
pub struct Counted(Arc<Mutex<Vec<Count>>>);

impl Counted {
    /// Records that `count`'s bucket counted the request.
    pub fn push(&self, count: Count) {
        self.counts().push(count);
    }

    /// The bucket that decided the response: one that refused the request if any did, and
    /// otherwise the one with the fewest requests left; of those that tie, the one whose window
    /// ends last, so a client that waits for it waits long enough (PLATFORM-056).
    pub fn tightest(&self) -> Option<Count> {
        self.counts().iter().copied().min_by(|a, b| {
            b.refused()
                .cmp(&a.refused())
                .then(a.remaining().cmp(&b.remaining()))
                .then(b.resets_in.cmp(&a.resets_in))
        })
    }

    /// The counts. A lock that a panic poisoned still holds whole counts, since a push only
    /// appends, so its data is taken as it is.
    fn counts(&self) -> std::sync::MutexGuard<'_, Vec<Count>> {
        self.0.lock().held()
    }
}

/// The rate limits a module checks for one request, such as the sign-in email's (AUTH-006). Each
/// count joins the request's [`Counted`], so its headers can describe it.
#[derive(Clone)]
pub struct RateLimits {
    limiter: RateLimiter,
    counted: Counted,
}

impl std::fmt::Debug for RateLimits {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("RateLimits").finish_non_exhaustive()
    }
}

impl RateLimits {
    /// The limits of a request that `counted` records.
    pub fn new(limiter: RateLimiter, counted: Counted) -> Self {
        Self { limiter, counted }
    }

    /// Counts the request in the bucket of `bucket`'s kind for `value`, a per-action limit's that
    /// the module names, and refuses it once the bucket is full (PLATFORM-011). A request it lets
    /// through gets the proof that a per-action limit counted it, which sending an email takes
    /// (SEC-13).
    pub async fn check(&self, bucket: Bucket, value: &[u8]) -> Result<Checked, LimitError> {
        self.count(bucket, value).await?;
        Ok(Checked(()))
    }

    /// Counts the request in the user limit's bucket, `bucket`, for `value`, the user's ID, and
    /// refuses it once the bucket is full, as [`RateLimits::check`] counts a per-action limit's,
    /// but gives no proof: the user limit counts each request of the user, and no action
    /// (PLATFORM-054).
    pub(crate) async fn check_user(&self, bucket: Bucket, value: &[u8]) -> Result<(), LimitError> {
        self.count(bucket, value).await
    }

    /// Counts the request in the bucket of `bucket`'s kind for `value`, records the count among
    /// the request's, and refuses the request once the bucket is full (PLATFORM-011).
    async fn count(&self, bucket: Bucket, value: &[u8]) -> Result<(), LimitError> {
        let count = self.limiter.count(bucket, value).await?;
        self.counted.push(count);
        if count.refused() {
            return Err(LimitError::RateLimited);
        }
        Ok(())
    }
}

/// The proof that an email may be sent, which sending one takes, through `Mail::send` or
/// `Mail::send_now`, or by enqueuing a job whose run sends one, through
/// `UnitOfWork::enqueue_email`, so that no route's action sends one that no per-action limit
/// counted (SEC-13, ADR-0272). [`RateLimits::check`] gives one once a per-action limit counted the
/// route's action and let it through. The dispatcher gives one to each run of a job that
/// `enqueue_email` enqueued, for the one that the enqueue took, and an account's `Erasure` one to
/// its deletion's email, for the one that `Erasure::own` took, or, for the operator's deletion,
/// for the operator's. [`Checked::operator`] gives one for an email that a subcommand that an
/// operator runs sends, which no per-action limit counts, since no route's action sends it.
#[derive(Debug)]
pub struct Checked(());

impl Checked {
    /// The proof that `platform` gives: to each run of a job that `UnitOfWork::enqueue_email`
    /// enqueued, for the one that the enqueue took, and to the email of an account's deletion,
    /// through `Erasure::checked`, for the one that `Erasure::own` took, or, for the operator's
    /// deletion, which no per-action limit counts, as the operator's.
    pub(crate) fn new() -> Self {
        Self(())
    }

    /// The proof for an email that a subcommand that an operator runs sends, which no per-action
    /// limit counts: the limits are those of a route's actions, and only the operator, on the
    /// deployment's server, runs a subcommand (SEC-13). Only such a subcommand calls it; clippy
    /// bans it elsewhere.
    pub fn operator() -> Self {
        Self(())
    }

    /// The proof for the tests, which send emails and enqueue jobs that no per-action limit
    /// counted.
    #[cfg(feature = "test-support")]
    pub fn for_tests() -> Self {
        Self(())
    }
}

/// A rate limit refused the request, or couldn't count it. A refusal answers as
/// [`RequestError::RateLimited`] does, whose code, title and category it takes.
#[derive(Debug, thiserror::Error)]
pub enum LimitError {
    /// The bucket is full (PLATFORM-054).
    #[error("a rate limit refused the request")]
    RateLimited,
    /// The count failed.
    #[error(transparent)]
    Internal(#[from] Internal),
}

impl ErrorCode for LimitError {
    fn code(&self) -> &'static str {
        match self {
            Self::RateLimited => RequestError::RateLimited.code(),
            Self::Internal(error) => error.code(),
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Self::RateLimited => RequestError::RateLimited.title(),
            Self::Internal(error) => error.title(),
        }
    }

    fn category(&self) -> Category {
        match self {
            Self::RateLimited => RequestError::RateLimited.category(),
            Self::Internal(_) => Category::Internal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUCKET: Bucket = Bucket {
        name: "ip",
        limit: 10,
        window: Duration::from_secs(60),
    };

    fn count(bucket: Bucket, count: u32, resets_in: u64) -> Count {
        Count {
            bucket,
            count,
            resets_in: Duration::from_secs(resets_in),
            bytes: false,
        }
    }

    #[test]
    fn platform_054_an_ipv6_client_counts_by_its_64_prefix() {
        let first: IpAddr = "2001:db8:1:2::1".parse().unwrap();
        let same: IpAddr = "2001:db8:1:2:ffff::9".parse().unwrap();
        let other: IpAddr = "2001:db8:1:3::1".parse().unwrap();
        assert_eq!(address(first), address(same));
        assert_ne!(address(first), address(other));
    }

    #[test]
    fn platform_053_an_ipv4_address_mapped_into_ipv6_counts_as_its_ipv4_address() {
        let mapped: IpAddr = "::ffff:192.0.2.1".parse().unwrap();
        let plain: IpAddr = "192.0.2.1".parse().unwrap();
        assert_eq!(address(mapped), address(plain));
    }

    #[test]
    fn platform_056_the_tightest_bucket_has_the_fewest_requests_left() {
        let counted = Counted::default();
        let user = Bucket {
            name: "user",
            limit: 5,
            ..BUCKET
        };
        counted.push(count(BUCKET, 3, 40));
        counted.push(count(user, 2, 50));
        let tightest = counted.tightest().unwrap();
        assert_eq!(tightest.bucket.name, "user");
        assert_eq!(tightest.remaining(), 3);
    }

    #[test]
    fn platform_056_a_bucket_that_refused_decides_over_one_merely_full() {
        let counted = Counted::default();
        counted.push(count(BUCKET, 10, 600));
        counted.push(count(
            Bucket {
                name: "user",
                ..BUCKET
            },
            11,
            5,
        ));
        assert_eq!(counted.tightest().unwrap().bucket.name, "user");
    }

    #[test]
    fn platform_056_of_two_full_buckets_the_tightest_ends_last() {
        let counted = Counted::default();
        counted.push(count(BUCKET, 11, 10));
        counted.push(count(
            Bucket {
                name: "sign_in",
                ..BUCKET
            },
            12,
            600,
        ));
        assert_eq!(counted.tightest().unwrap().bucket.name, "sign_in");
    }

    #[test]
    fn platform_056_of_two_buckets_with_as_few_requests_left_the_tightest_ends_last() {
        let counted = Counted::default();
        counted.push(count(BUCKET, 3, 10));
        counted.push(count(
            Bucket {
                name: "user",
                ..BUCKET
            },
            3,
            600,
        ));
        let tightest = counted.tightest().unwrap();
        assert_eq!(tightest.bucket.name, "user");
        assert_eq!(tightest.remaining(), 7);
    }
}
