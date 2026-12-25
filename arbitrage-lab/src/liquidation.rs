//! Read-only, protocol-neutral liquidation admission and sizing.
//! Protocol adapters must normalize fresh reserve/oracle data into this model.
//! All values are integer quote units; stale Obligation aggregates and floats
//! are not accepted by this layer. This module never signs or submits.

use crate::math::kamino_flash_loan_fee;
use std::collections::BTreeSet;

const BPS: u128 = 10_000;
const COARSE_STEPS: u128 = 128;
const MAX_EVALUATIONS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashFeeModel {
    BasisPoints(u32),
    KaminoU68F60(u64),
}

impl FlashFeeModel {
    pub fn fee_raw(self, principal_raw: u128) -> Option<u128> {
        if principal_raw == 0 {
            return None;
        }
        match self {
            Self::BasisPoints(bps) if u128::from(bps) <= BPS => principal_raw
                .checked_mul(u128::from(bps))
                .and_then(|v| v.checked_add(BPS - 1))
                .map(|v| v / BPS),
            Self::BasisPoints(_) => None,
            Self::KaminoU68F60(sf) => kamino_flash_loan_fee(principal_raw, sf).ok(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashLoanSource {
    pub provider_id: String,
    pub mint: String,
    pub available_raw: u128,
    pub fee_model: FlashFeeModel,
    pub slot: u64,
    pub enabled: bool,
    pub flash_loan_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollateralPosition {
    pub reserve: String,
    pub mint: String,
    pub market_value_quote_raw: u128,
    pub liquidation_threshold_bps: u32,
    pub loan_to_value_bps: u32,
    pub min_liquidation_bonus_bps: u32,
    pub max_liquidation_bonus_bps: u32,
    pub bad_debt_liquidation_bonus_bps: u32,
    pub elevation_group_max_liquidation_bonus_bps: Option<u32>,
    pub protocol_liquidation_fee_bps: u32,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebtPosition {
    pub reserve: String,
    pub mint: String,
    pub market_value_quote_raw: u128,
    pub borrow_factor_bps: u32,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionSnapshot {
    pub protocol_id: String,
    pub market: String,
    pub obligation: String,
    pub owner: String,
    pub slot: u64,
    pub current_slot: u64,
    pub max_age_slots: u64,
    pub same_source_same_slot: bool,
    pub prices_verified: bool,
    pub collaterals: Vec<CollateralPosition>,
    pub debts: Vec<DebtPosition>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidationRules {
    pub max_debt_close_factor_bps: u32,
    pub full_close_factor_ltv_bps: u32,
    pub bad_debt_ltv_bps: u32,
    pub max_liquidatable_debt_value_quote_raw: u128,
    pub min_full_liquidation_value_quote_raw: u128,
    pub min_value_skip_liquidation_ltv_checks_quote_raw: u128,
    pub min_value_skip_liquidation_bf_checks_quote_raw: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiquidationReject {
    MissingPosition,
    StaleSnapshot,
    MixedSourceOrSlot,
    UnverifiedOracle,
    NoCollateral,
    NoDebt,
    NotLiquidatable,
    NoSeizableCollateral,
    NoEligibleDebt,
    InvalidRules,
    ZeroLiquidationCapacity,
    UnknownCosts,
    NoExecutableQuote,
    NoPositiveNetProfit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidationPair {
    pub collateral_reserve: String,
    pub collateral_mint: String,
    pub debt_reserve: String,
    pub debt_mint: String,
    pub collateral_value_quote_raw: u128,
    pub debt_value_quote_raw: u128,
    pub collateral_threshold_bps: u32,
    pub debt_borrow_factor_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidationCandidate {
    pub protocol_id: String,
    pub market: String,
    pub obligation: String,
    pub owner: String,
    pub slot: u64,
    pub pair: LiquidationPair,
    pub deposited_value_quote_raw: u128,
    pub actual_debt_value_quote_raw: u128,
    pub risk_adjusted_debt_value_quote_raw: u128,
    pub unhealthy_borrow_value_quote_raw: u128,
    pub actual_ltv_bps: u32,
    pub risk_adjusted_ltv_bps: u32,
    pub health_limit_ltv_bps: u32,
    pub liquidation_bonus_bps: u32,
    pub protocol_fee_bps: u32,
    pub max_repay_value_quote_raw: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidationAnalysis {
    pub candidate: LiquidationCandidate,
    pub close_factor_bps: u32,
}

pub trait ExactLiquidationRoute {
    fn provider_id(&self) -> &str;
    fn flash_mint(&self) -> &str;
    fn debt_mint(&self) -> &str;
    fn collateral_mint(&self) -> &str;
    /// Net debt value in flash-asset quote units after input-side costs.
    fn debt_value_for_borrow(&self, flash_borrow_raw: u128) -> Option<u128>;
    /// Net flash-asset output from selling received collateral after output costs.
    fn flash_out_for_collateral(&self, collateral_value_quote_raw: u128) -> Option<u128>;
    fn max_borrow_raw(&self) -> Option<u128>;
    fn boundary_borrow_raw(&self) -> Vec<u128>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidationEvaluation {
    pub candidate: LiquidationCandidate,
    pub provider_id: String,
    pub flash_mint: String,
    pub flash_borrow_raw: u128,
    pub debt_repay_value_quote_raw: u128,
    pub collateral_seized_value_quote_raw: u128,
    pub protocol_fee_value_quote_raw: u128,
    pub collateral_to_liquidator_quote_raw: u128,
    pub flash_fee_raw: u128,
    pub fixed_costs_raw: u128,
    pub flash_out_raw: u128,
    pub net_profit_raw: i128,
    pub evaluations_used: usize,
    pub profitable: bool,
}

fn ceil_div(n: u128, d: u128) -> Option<u128> {
    if d == 0 {
        None
    } else {
        n.checked_add(d - 1).map(|v| v / d)
    }
}
fn mul_div_floor(a: u128, b: u128, d: u128) -> Option<u128> {
    if d == 0 {
        None
    } else {
        a.checked_mul(b).map(|v| v / d)
    }
}
fn mul_div_ceil(a: u128, b: u128, d: u128) -> Option<u128> {
    ceil_div(a.checked_mul(b)?, d)
}
fn ratio_bps_ceil(n: u128, d: u128) -> Option<u32> {
    u32::try_from(mul_div_ceil(n, BPS, d)?).ok()
}
fn valid_rules(r: &LiquidationRules) -> bool {
    r.max_debt_close_factor_bps > 0
        && r.max_debt_close_factor_bps <= 10_000
        && r.full_close_factor_ltv_bps <= 20_000
        && r.bad_debt_ltv_bps <= 20_000
        && r.max_liquidatable_debt_value_quote_raw > 0
}

/// Recompute health from fresh per-reserve values and risk parameters.
/// Risk-adjusted debt is rounded up; unhealthy collateral value is rounded down.
pub fn analyze_position(
    p: &PositionSnapshot,
    r: &LiquidationRules,
) -> Result<LiquidationAnalysis, LiquidationReject> {
    if p.obligation.is_empty() || p.market.is_empty() {
        return Err(LiquidationReject::MissingPosition);
    }
    if p.current_slot < p.slot || p.current_slot.saturating_sub(p.slot) > p.max_age_slots {
        return Err(LiquidationReject::StaleSnapshot);
    }
    if !p.same_source_same_slot {
        return Err(LiquidationReject::MixedSourceOrSlot);
    }
    if !p.prices_verified {
        return Err(LiquidationReject::UnverifiedOracle);
    }
    if !valid_rules(r) {
        return Err(LiquidationReject::InvalidRules);
    }

    let cs: Vec<&CollateralPosition> = p
        .collaterals
        .iter()
        .filter(|x| x.active && x.market_value_quote_raw > 0)
        .collect();
    let ds: Vec<&DebtPosition> = p
        .debts
        .iter()
        .filter(|x| x.active && x.market_value_quote_raw > 0)
        .collect();
    if cs.is_empty() {
        return Err(LiquidationReject::NoCollateral);
    }
    if ds.is_empty() {
        return Err(LiquidationReject::NoDebt);
    }

    let deposited = cs
        .iter()
        .try_fold(0u128, |s, x| s.checked_add(x.market_value_quote_raw))
        .ok_or(LiquidationReject::InvalidRules)?;
    let actual_debt = ds
        .iter()
        .try_fold(0u128, |s, x| s.checked_add(x.market_value_quote_raw))
        .ok_or(LiquidationReject::InvalidRules)?;
    let unhealthy = cs
        .iter()
        .try_fold(0u128, |s, x| {
            s.checked_add(mul_div_floor(
                x.market_value_quote_raw,
                u128::from(x.liquidation_threshold_bps),
                BPS,
            )?)
        })
        .ok_or(LiquidationReject::InvalidRules)?;
    let adjusted_debt = ds
        .iter()
        .try_fold(0u128, |s, x| {
            s.checked_add(mul_div_ceil(
                x.market_value_quote_raw,
                u128::from(x.borrow_factor_bps),
                BPS,
            )?)
        })
        .ok_or(LiquidationReject::InvalidRules)?;
    if deposited == 0 || actual_debt == 0 || unhealthy == 0 {
        return Err(LiquidationReject::InvalidRules);
    }
    // Match the pinned KLend 0.12.0 predicate exactly: debt must exceed
    // unhealthy value; equality is not liquidatable.
    if adjusted_debt <= unhealthy {
        return Err(LiquidationReject::NotLiquidatable);
    }

    let actual_ltv =
        ratio_bps_ceil(actual_debt, deposited).ok_or(LiquidationReject::InvalidRules)?;
    let risk_ltv =
        ratio_bps_ceil(adjusted_debt, deposited).ok_or(LiquidationReject::InvalidRules)?;
    let health_ltv = u32::try_from(
        mul_div_floor(unhealthy, BPS, deposited).ok_or(LiquidationReject::InvalidRules)?,
    )
    .map_err(|_| LiquidationReject::InvalidRules)?;

    let seizable: Vec<&CollateralPosition> = cs
        .iter()
        .copied()
        .filter(|x| x.loan_to_value_bps > 0)
        .collect();
    if seizable.is_empty() {
        return Err(LiquidationReject::NoSeizableCollateral);
    }
    let skip_collateral_priority = deposited <= r.min_value_skip_liquidation_ltv_checks_quote_raw;
    let skip_debt_priority = actual_debt <= r.min_value_skip_liquidation_bf_checks_quote_raw;
    let collateral = if skip_collateral_priority {
        seizable
            .iter()
            .copied()
            .max_by_key(|x| x.market_value_quote_raw)
    } else {
        seizable.iter().copied().min_by_key(|x| {
            (
                x.liquidation_threshold_bps,
                u128::MAX - x.market_value_quote_raw,
            )
        })
    }
    .ok_or(LiquidationReject::NoSeizableCollateral)?;
    let debt = if skip_debt_priority {
        ds.iter().copied().max_by_key(|x| x.market_value_quote_raw)
    } else {
        ds.iter()
            .copied()
            .max_by_key(|x| (x.borrow_factor_bps, x.market_value_quote_raw))
    }
    .ok_or(LiquidationReject::NoEligibleDebt)?;

    if collateral.min_liquidation_bonus_bps > collateral.max_liquidation_bonus_bps
        || collateral.max_liquidation_bonus_bps > 10_000
        || collateral.bad_debt_liquidation_bonus_bps > 10_000
        || collateral
            .elevation_group_max_liquidation_bonus_bps
            .is_some_and(|v| v > 10_000)
        || collateral.protocol_liquidation_fee_bps > 10_000
    {
        return Err(LiquidationReject::InvalidRules);
    }
    let base_bonus = if risk_ltv >= r.bad_debt_ltv_bps {
        collateral.bad_debt_liquidation_bonus_bps
    } else {
        collateral
            .min_liquidation_bonus_bps
            .max(risk_ltv.saturating_sub(health_ltv))
    };
    let headroom = if actual_debt >= deposited {
        0
    } else {
        u32::try_from(
            mul_div_floor(deposited - actual_debt, BPS, deposited)
                .ok_or(LiquidationReject::InvalidRules)?,
        )
        .map_err(|_| LiquidationReject::InvalidRules)?
    };
    let group_cap = collateral
        .elevation_group_max_liquidation_bonus_bps
        .unwrap_or(10_000);
    let bonus = base_bonus
        .min(collateral.max_liquidation_bonus_bps)
        .min(group_cap)
        .min(headroom);
    if bonus == 0 {
        return Err(LiquidationReject::ZeroLiquidationCapacity);
    }

    let close_factor = if risk_ltv >= r.full_close_factor_ltv_bps
        || actual_debt <= r.min_full_liquidation_value_quote_raw
    {
        10_000
    } else {
        r.max_debt_close_factor_bps
    };
    let close_cap = mul_div_floor(debt.market_value_quote_raw, u128::from(close_factor), BPS)
        .ok_or(LiquidationReject::InvalidRules)?;
    let collateral_cap = mul_div_floor(
        collateral.market_value_quote_raw,
        BPS,
        BPS + u128::from(bonus),
    )
    .ok_or(LiquidationReject::InvalidRules)?;
    let max_repay = close_cap
        .min(r.max_liquidatable_debt_value_quote_raw)
        .min(collateral_cap)
        .min(debt.market_value_quote_raw);
    if max_repay == 0 {
        return Err(LiquidationReject::ZeroLiquidationCapacity);
    }

    Ok(LiquidationAnalysis {
        candidate: LiquidationCandidate {
            protocol_id: p.protocol_id.clone(),
            market: p.market.clone(),
            obligation: p.obligation.clone(),
            owner: p.owner.clone(),
            slot: p.slot,
            pair: LiquidationPair {
                collateral_reserve: collateral.reserve.clone(),
                collateral_mint: collateral.mint.clone(),
                debt_reserve: debt.reserve.clone(),
                debt_mint: debt.mint.clone(),
                collateral_value_quote_raw: collateral.market_value_quote_raw,
                debt_value_quote_raw: debt.market_value_quote_raw,
                collateral_threshold_bps: collateral.liquidation_threshold_bps,
                debt_borrow_factor_bps: debt.borrow_factor_bps,
            },
            deposited_value_quote_raw: deposited,
            actual_debt_value_quote_raw: actual_debt,
            risk_adjusted_debt_value_quote_raw: adjusted_debt,
            unhealthy_borrow_value_quote_raw: unhealthy,
            actual_ltv_bps: actual_ltv,
            risk_adjusted_ltv_bps: risk_ltv,
            health_limit_ltv_bps: health_ltv,
            liquidation_bonus_bps: bonus,
            protocol_fee_bps: collateral.protocol_liquidation_fee_bps,
            max_repay_value_quote_raw: max_repay,
        },
        close_factor_bps: close_factor,
    })
}

fn liquidation_amounts(debt: u128, bonus_bps: u32, protocol_fee_bps: u32) -> Option<(u128, u128)> {
    let bonus = mul_div_ceil(debt, u128::from(bonus_bps), BPS)?;
    let seized = debt.checked_add(bonus)?;
    let protocol_fee = mul_div_ceil(bonus, u128::from(protocol_fee_bps), BPS)?;
    Some((seized, seized.checked_sub(protocol_fee)?))
}

fn evaluate_size<R: ExactLiquidationRoute>(
    c: &LiquidationCandidate,
    s: &FlashLoanSource,
    route: &R,
    borrow: u128,
    fixed_costs: u128,
) -> Option<LiquidationEvaluation> {
    if borrow == 0 || borrow > s.available_raw {
        return None;
    }
    let debt = route.debt_value_for_borrow(borrow)?;
    if debt == 0 || debt > c.max_repay_value_quote_raw {
        return None;
    }
    let (seized, to_liquidator) =
        liquidation_amounts(debt, c.liquidation_bonus_bps, c.protocol_fee_bps)?;
    let out = route.flash_out_for_collateral(to_liquidator)?;
    let fee = s.fee_model.fee_raw(borrow)?;
    let costs = borrow.checked_add(fee)?.checked_add(fixed_costs)?;
    let net = i128::try_from(out)
        .ok()?
        .checked_sub(i128::try_from(costs).ok()?)?;
    Some(LiquidationEvaluation {
        candidate: c.clone(),
        provider_id: s.provider_id.clone(),
        flash_mint: s.mint.clone(),
        flash_borrow_raw: borrow,
        debt_repay_value_quote_raw: debt,
        collateral_seized_value_quote_raw: seized,
        protocol_fee_value_quote_raw: seized.checked_sub(to_liquidator)?,
        collateral_to_liquidator_quote_raw: to_liquidator,
        flash_fee_raw: fee,
        fixed_costs_raw: fixed_costs,
        flash_out_raw: out,
        net_profit_raw: net,
        evaluations_used: 0,
        profitable: net > 0,
    })
}

/// Evaluate all enabled, same-slot funding assets and exact routes. Unknown
/// network costs, reserve availability, fee terms or route quotes fail closed.
pub fn optimize_liquidation<R: ExactLiquidationRoute>(
    a: &LiquidationAnalysis,
    sources: &[FlashLoanSource],
    routes: &[R],
    fixed_costs_raw: Option<u128>,
    min_net_profit_raw: u128,
) -> Result<LiquidationEvaluation, LiquidationReject> {
    let fixed = fixed_costs_raw.ok_or(LiquidationReject::UnknownCosts)?;
    let mut best: Option<LiquidationEvaluation> = None;
    let mut evaluations = 0usize;
    for source in sources
        .iter()
        .filter(|s| s.enabled && s.flash_loan_enabled && s.slot == a.candidate.slot)
    {
        let route = routes.iter().find(|r| {
            r.provider_id() == source.provider_id
                && r.flash_mint() == source.mint
                && r.debt_mint() == a.candidate.pair.debt_mint
                && r.collateral_mint() == a.candidate.pair.collateral_mint
        });
        let Some(route) = route else {
            continue;
        };
        let Some(max) = route.max_borrow_raw() else {
            continue;
        };
        let max = max.min(source.available_raw);
        if max == 0 {
            continue;
        }
        let mut sizes = BTreeSet::new();
        sizes.insert(max);
        for i in 1..=COARSE_STEPS {
            if let Some(v) = max.checked_mul(i).map(|x| x / COARSE_STEPS) {
                if v > 0 {
                    sizes.insert(v);
                }
            }
        }
        for boundary in route
            .boundary_borrow_raw()
            .into_iter()
            .filter(|v| *v > 0 && *v <= max)
        {
            sizes.insert(boundary);
            for delta in 1..=4u128 {
                if let Some(v) = boundary.checked_sub(delta) {
                    if v > 0 {
                        sizes.insert(v);
                    }
                }
                if let Some(v) = boundary.checked_add(delta) {
                    if v <= max {
                        sizes.insert(v);
                    }
                }
            }
        }
        for size in sizes {
            if evaluations >= MAX_EVALUATIONS {
                break;
            }
            evaluations += 1;
            if let Some(mut value) = evaluate_size(&a.candidate, source, route, size, fixed) {
                value.evaluations_used = evaluations;
                let replace = best.as_ref().is_none_or(|old| {
                    value.net_profit_raw > old.net_profit_raw
                        || (value.net_profit_raw == old.net_profit_raw
                            && value.flash_borrow_raw < old.flash_borrow_raw)
                });
                if replace {
                    best = Some(value);
                }
            }
        }
        if evaluations >= MAX_EVALUATIONS {
            break;
        }
    }
    let mut best = best.ok_or(LiquidationReject::NoExecutableQuote)?;
    best.evaluations_used = evaluations;
    best.profitable = best.net_profit_raw > 0
        && u128::try_from(best.net_profit_raw).is_ok_and(|v| v >= min_net_profit_raw);
    if !best.profitable {
        return Err(LiquidationReject::NoPositiveNetProfit);
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> LiquidationRules {
        LiquidationRules {
            max_debt_close_factor_bps: 5_000,
            full_close_factor_ltv_bps: 9_500,
            bad_debt_ltv_bps: 9_900,
            max_liquidatable_debt_value_quote_raw: 1_000_000,
            min_full_liquidation_value_quote_raw: 2_000,
            min_value_skip_liquidation_ltv_checks_quote_raw: 1_000,
            min_value_skip_liquidation_bf_checks_quote_raw: 1_000,
        }
    }
    fn position() -> PositionSnapshot {
        PositionSnapshot {
            protocol_id: "kamino-klend".into(),
            market: "market".into(),
            obligation: "obligation".into(),
            owner: "owner".into(),
            slot: 100,
            current_slot: 100,
            max_age_slots: 2,
            same_source_same_slot: true,
            prices_verified: true,
            collaterals: vec![CollateralPosition {
                reserve: "collateral-a".into(),
                mint: "COLL-A".into(),
                market_value_quote_raw: 15_000,
                liquidation_threshold_bps: 8_000,
                loan_to_value_bps: 7_500,
                min_liquidation_bonus_bps: 500,
                max_liquidation_bonus_bps: 1_000,
                bad_debt_liquidation_bonus_bps: 100,
                elevation_group_max_liquidation_bonus_bps: None,
                protocol_liquidation_fee_bps: 2_500,
                active: true,
            }],
            debts: vec![DebtPosition {
                reserve: "debt-a".into(),
                mint: "DEBT-A".into(),
                market_value_quote_raw: 12_500,
                borrow_factor_bps: 10_000,
                active: true,
            }],
        }
    }
    struct LinearRoute {
        provider: String,
        flash: String,
        debt: String,
        collateral: String,
        max: u128,
        output_bps: u32,
    }
    impl ExactLiquidationRoute for LinearRoute {
        fn provider_id(&self) -> &str {
            &self.provider
        }
        fn flash_mint(&self) -> &str {
            &self.flash
        }
        fn debt_mint(&self) -> &str {
            &self.debt
        }
        fn collateral_mint(&self) -> &str {
            &self.collateral
        }
        fn debt_value_for_borrow(&self, n: u128) -> Option<u128> {
            n.checked_mul(9_900)?.checked_div(10_000)
        }
        fn flash_out_for_collateral(&self, n: u128) -> Option<u128> {
            n.checked_mul(u128::from(self.output_bps))?
                .checked_div(10_000)
        }
        fn max_borrow_raw(&self) -> Option<u128> {
            Some(self.max)
        }
        fn boundary_borrow_raw(&self) -> Vec<u128> {
            vec![5_000]
        }
    }

    #[test]
    fn computes_health_and_selects_priority_pair() {
        let mut p = position();
        p.collaterals.push(CollateralPosition {
            reserve: "c2".into(),
            mint: "C2".into(),
            market_value_quote_raw: 10_000,
            liquidation_threshold_bps: 7_500,
            loan_to_value_bps: 7_000,
            min_liquidation_bonus_bps: 500,
            max_liquidation_bonus_bps: 1_000,
            bad_debt_liquidation_bonus_bps: 100,
            elevation_group_max_liquidation_bonus_bps: None,
            protocol_liquidation_fee_bps: 2_500,
            active: true,
        });
        p.debts.push(DebtPosition {
            reserve: "d2".into(),
            mint: "D2".into(),
            market_value_quote_raw: 7_000,
            borrow_factor_bps: 12_000,
            active: true,
        });
        let a = analyze_position(&p, &rules());
        assert!(a.is_ok());
        if let Ok(a) = a {
            assert_eq!(a.candidate.pair.collateral_reserve, "c2");
            assert_eq!(a.candidate.pair.debt_reserve, "d2");
        }
    }
    #[test]
    fn stale_mixed_slot_and_unverified_prices_fail_closed() {
        let mut p = position();
        p.current_slot = 104;
        assert_eq!(
            analyze_position(&p, &rules()),
            Err(LiquidationReject::StaleSnapshot)
        );
        p.current_slot = 100;
        p.same_source_same_slot = false;
        assert_eq!(
            analyze_position(&p, &rules()),
            Err(LiquidationReject::MixedSourceOrSlot)
        );
        p.same_source_same_slot = true;
        p.prices_verified = false;
        assert_eq!(
            analyze_position(&p, &rules()),
            Err(LiquidationReject::UnverifiedOracle)
        );
    }
    #[test]
    fn healthy_position_is_not_liquidatable() {
        let mut p = position();
        p.debts[0].market_value_quote_raw = 10_000;
        assert_eq!(
            analyze_position(&p, &rules()),
            Err(LiquidationReject::NotLiquidatable)
        );
    }
    #[test]
    fn exact_unhealthy_threshold_is_not_liquidatable() {
        let mut p = position();
        // 12,000 debt equals 15,000 collateral * 80% liquidation threshold.
        p.debts[0].market_value_quote_raw = 12_000;
        assert_eq!(
            analyze_position(&p, &rules()),
            Err(LiquidationReject::NotLiquidatable)
        );
    }

    #[test]
    fn non_seizable_zero_ltv_collateral_is_rejected() {
        let mut p = position();
        p.collaterals[0].loan_to_value_bps = 0;
        assert_eq!(
            analyze_position(&p, &rules()),
            Err(LiquidationReject::NoSeizableCollateral)
        );
    }
    #[test]
    fn close_factor_and_bonus_cap_repay_capacity() {
        let a = analyze_position(&position(), &rules());
        assert!(a.is_ok());
        if let Ok(a) = a {
            assert_eq!(a.close_factor_bps, 5_000);
            assert_eq!(a.candidate.max_repay_value_quote_raw, 6_250);
            assert_eq!(a.candidate.liquidation_bonus_bps, 500);
        }
    }
    #[test]
    fn multi_asset_funding_chooses_best_exact_route() {
        let a = analyze_position(&position(), &rules());
        assert!(a.is_ok());
        let Some(a) = a.ok() else {
            return;
        };
        let sources = vec![
            FlashLoanSource {
                provider_id: "kamino".into(),
                mint: "WSOL".into(),
                available_raw: 20_000,
                fee_model: FlashFeeModel::KaminoU68F60(11_529_215_046_068),
                slot: 100,
                enabled: true,
                flash_loan_enabled: true,
            },
            FlashLoanSource {
                provider_id: "other-provider".into(),
                mint: "USDC".into(),
                available_raw: 20_000,
                fee_model: FlashFeeModel::BasisPoints(1),
                slot: 100,
                enabled: true,
                flash_loan_enabled: true,
            },
        ];
        let routes = vec![
            LinearRoute {
                provider: "kamino".into(),
                flash: "WSOL".into(),
                debt: "DEBT-A".into(),
                collateral: "COLL-A".into(),
                max: 10_000,
                output_bps: 10_100,
            },
            LinearRoute {
                provider: "other-provider".into(),
                flash: "USDC".into(),
                debt: "DEBT-A".into(),
                collateral: "COLL-A".into(),
                max: 10_000,
                output_bps: 10_250,
            },
        ];
        let best = optimize_liquidation(&a, &sources, &routes, Some(5), 1);
        assert!(best.is_ok());
        if let Ok(best) = best {
            assert!(best.net_profit_raw > 0);
            assert_eq!(best.provider_id, "other-provider");
            assert!(best.evaluations_used <= MAX_EVALUATIONS);
        }
    }
    #[test]
    fn unknown_costs_and_missing_routes_fail_closed() {
        let a = analyze_position(&position(), &rules());
        assert!(a.is_ok());
        let Some(a) = a.ok() else {
            return;
        };
        let source = FlashLoanSource {
            provider_id: "kamino".into(),
            mint: "WSOL".into(),
            available_raw: 20_000,
            fee_model: FlashFeeModel::BasisPoints(1),
            slot: 100,
            enabled: true,
            flash_loan_enabled: true,
        };
        assert_eq!(
            optimize_liquidation::<LinearRoute>(&a, std::slice::from_ref(&source), &[], Some(0), 1),
            Err(LiquidationReject::NoExecutableQuote)
        );
        let route = LinearRoute {
            provider: "kamino".into(),
            flash: "WSOL".into(),
            debt: "DEBT-A".into(),
            collateral: "COLL-A".into(),
            max: 10_000,
            output_bps: 10_300,
        };
        assert_eq!(
            optimize_liquidation(&a, &[source], &[route], None, 1),
            Err(LiquidationReject::UnknownCosts)
        );
    }
    #[test]
    fn protocol_fee_is_taken_from_bonus_only() {
        assert_eq!(
            liquidation_amounts(10_000, 500, 2_500),
            Some((10_500, 10_375))
        );
    }
    #[test]
    fn kamino_live_fee_model_rejects_disabled_sentinel() {
        assert!(FlashFeeModel::KaminoU68F60(11_529_215_046_068)
            .fee_raw(1_000_000)
            .is_some());
        assert!(FlashFeeModel::KaminoU68F60(u64::MAX)
            .fee_raw(1_000_000)
            .is_none());
    }
}
